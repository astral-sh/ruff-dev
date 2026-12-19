//! Boolean narrowing for a single place.
//!
//! Keep the condition as a tree until we know the subject. For example, the false branch
//! of `(x is not None and x == "a") or (x is not None and x == "b") or ...` contributes
//! `(None | ~"a") & (None | ~"b") & ...`. Distributing eagerly doubles the number of
//! conjunctions at each step, even though most paths narrow `str | None` to `None`.
//!
//! [`Paths`] compiles each alias once. The caller keeps its remaining checks on a stack.
//! We walk paths in the order of the distributed conjunctions, reusing exits from shared
//! aliases and skipping suffixes that can't change the union. Two details matter for
//! precision. A repeated generic filter can behave differently after intervening checks,
//! and union normalization can depend on how often a type occurs.

mod paths;

use std::rc::Rc;

use ruff_python_ast::BoolOp;
use rustc_hash::{FxHashMap, FxHashSet};

use self::paths::{Outputs, Paths, PrefixMatcher, Step};
use super::filter_generic_narrowing_constraint;
use crate::types::{IntersectionType, Type, UnionBuilder, UnionType};
use crate::{Db, FxOrderSet, ProgramEnvironment};

#[derive(Hash, PartialEq, Debug, Eq, Clone, Copy, get_size2::GetSize, salsa::SalsaValue)]
enum NarrowingOperation<'db> {
    /// Narrow the subject by intersecting it directly with this type.
    Intersection(Type<'db>),
    /// Narrow to this generic type while preserving type arguments already known about the subject.
    GenericFiltering(Type<'db>),
}

impl<'db> NarrowingOperation<'db> {
    const fn ty(self) -> Type<'db> {
        match self {
            Self::Intersection(ty) | Self::GenericFiltering(ty) => ty,
        }
    }

    fn apply(
        self,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        subject: Type<'db>,
    ) -> Type<'db> {
        match self {
            Self::Intersection(ty) => IntersectionType::from_two_elements(db, env, subject, ty),
            Self::GenericFiltering(ty) => filter_generic_narrowing_constraint(db, env, subject, ty),
        }
    }
}

#[derive(Hash, PartialEq, Debug, Eq, Clone, get_size2::GetSize, salsa::SalsaValue)]
pub(crate) struct NarrowingConstraint<'db>(NarrowingConstraintKind<'db>);

/// Keep the common single-operation case inline.
#[derive(Hash, PartialEq, Debug, Eq, Clone, get_size2::GetSize, salsa::SalsaValue)]
enum NarrowingConstraintKind<'db> {
    Intersection(NarrowingOperation<'db>),
    Replacement(Type<'db>),
    Combined(Box<CombinedNarrowingConstraint<'db>>),
    Alias(AliasedConstraint<'db>, ConstraintForm),
}

/// Track these properties as we merge operands so we can simplify a constraint
/// without walking its tree or expanding shared aliases.
#[derive(Hash, PartialEq, Debug, Eq, Clone, Copy, get_size2::GetSize, salsa::SalsaValue)]
enum ConstraintForm {
    /// Only intersections joined by `and`.
    PureConjunction,
    /// Every path replaces the incoming type at least once.
    ReplacesSubject,
    Other,
}

/// If two aliases both refer to the previous pair of aliases, inlining their constraints
/// doubles the tree at each level. Intern the operands so enclosing constraints can
/// clone and hash the alias without walking its subtree.
#[salsa::interned(debug, heap_size=ruff_memory_usage::heap_size)]
struct AliasedConstraint<'db> {
    #[returns(copy)]
    op: BoolOp,
    #[returns(deref)]
    operands: Box<[NarrowingConstraint<'db>]>,
}

impl get_size2::GetSize for AliasedConstraint<'_> {}

#[derive(Hash, PartialEq, Debug, Eq, Clone, get_size2::GetSize, salsa::SalsaValue)]
struct CombinedNarrowingConstraint<'db> {
    op: BoolOp,
    form: ConstraintForm,
    operands: Vec<NarrowingConstraint<'db>>,
}

impl<'db> From<Type<'db>> for NarrowingConstraint<'db> {
    fn from(constraint: Type<'db>) -> Self {
        Self::intersection(constraint)
    }
}

impl<'db> NarrowingConstraint<'db> {
    pub(crate) fn intersection(ty: Type<'db>) -> Self {
        Self(NarrowingConstraintKind::Intersection(
            NarrowingOperation::Intersection(ty),
        ))
    }

    pub(super) fn generic_filtering(ty: Type<'db>) -> Self {
        Self(NarrowingConstraintKind::Intersection(
            NarrowingOperation::GenericFiltering(ty),
        ))
    }

    pub(super) fn replacement(ty: Type<'db>) -> Self {
        Self(NarrowingConstraintKind::Replacement(ty))
    }

    fn form(&self) -> ConstraintForm {
        match &self.0 {
            NarrowingConstraintKind::Intersection(_) => ConstraintForm::PureConjunction,
            NarrowingConstraintKind::Replacement(_) => ConstraintForm::ReplacesSubject,
            NarrowingConstraintKind::Alias(_, form) => *form,
            NarrowingConstraintKind::Combined(combined) => combined.form,
        }
    }

    fn operands(&self, db: &'db dyn Db) -> &[Self] {
        match &self.0 {
            NarrowingConstraintKind::Alias(alias, _) => alias.operands(db),
            NarrowingConstraintKind::Combined(combined) => &combined.operands,
            _ => &[],
        }
    }

    pub(super) fn share_for_alias(&mut self, db: &'db dyn Db) {
        while let NarrowingConstraintKind::Combined(combined) = &mut self.0 {
            if combined.form == ConstraintForm::PureConjunction {
                // A conjunction applies each operation only on its first occurrence.
                // Reuse A in A and A, and the larger operand in A and (A and B) or
                // (A and B) and B. Alternatives and replacements can change how often
                // a result contributes to the union, so leave their grouping intact.
                combined.operands.dedup_by(|right, left| {
                    if left == right || left.operands(db).last() == Some(right) {
                        return true;
                    }
                    if right.operands(db).first() == Some(left) {
                        std::mem::swap(left, right);
                        return true;
                    }
                    false
                });
                if combined.operands.len() == 1 {
                    // The remaining operand may itself need interning.
                    *self = combined.operands.remove(0);
                    continue;
                }
            }
            let alias = AliasedConstraint::new(
                db,
                combined.op,
                std::mem::take(&mut combined.operands).into_boxed_slice(),
            );
            self.0 = NarrowingConstraintKind::Alias(alias, combined.form);
        }
    }

    pub(crate) fn merge_constraint_and(mut self, other: Self) -> Self {
        self.and_assign(other);
        self
    }

    pub(super) fn and_assign(&mut self, other: Self) {
        self.merge(BoolOp::And, other);
    }

    pub(super) fn merge_constraint_or(&mut self, other: Self) {
        self.merge(BoolOp::Or, other);
    }

    /// Flatten left-associative runs so long conditions stay shallow. Keep the grouping
    /// of a nested right operand when it determines which replacement paths are distinct.
    fn merge(&mut self, op: BoolOp, mut other: Self) {
        let form = match (op, self.form(), other.form()) {
            (BoolOp::And, _, ConstraintForm::ReplacesSubject) => {
                // A later replacement discards all earlier checks on this place.
                *self = other;
                return;
            }
            (BoolOp::And, ConstraintForm::PureConjunction, ConstraintForm::PureConjunction) => {
                ConstraintForm::PureConjunction
            }
            (BoolOp::And, ConstraintForm::ReplacesSubject, _)
            | (BoolOp::Or, ConstraintForm::ReplacesSubject, ConstraintForm::ReplacesSubject) => {
                ConstraintForm::ReplacesSubject
            }
            _ => ConstraintForm::Other,
        };

        // Repeating an intersection directly never changes an ordered conjunction.
        // Drop it here so successive reads can reuse the same narrowing input. Repeated
        // replacements, or intersections separated by a replacement, can still matter.
        if let NarrowingConstraintKind::Combined(left) = &mut self.0
            && left.op == op
        {
            if !matches!(other.0, NarrowingConstraintKind::Intersection(_))
                || left.operands.last() != Some(&other)
            {
                left.form = form;
                left.operands.push(other);
            }
            return;
        }

        if matches!(self.0, NarrowingConstraintKind::Intersection(_)) {
            if *self == other {
                return;
            }
            if let NarrowingConstraintKind::Combined(right) = &mut other.0
                && right.op == op
            {
                // Prepending an intersection cannot introduce another replacement.
                if right.operands.first() != Some(self) {
                    right.form = form;
                    right.operands.insert(0, self.clone());
                }
                *self = other;
                return;
            }
        }
        let left = std::mem::replace(self, Self::intersection(Type::Never));
        *self = Self(NarrowingConstraintKind::Combined(Box::new(
            CombinedNarrowingConstraint {
                op,
                form,
                operands: vec![left, other],
            },
        )));
    }

    pub(crate) fn apply_to(
        self,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        subject: Type<'db>,
    ) -> Type<'db> {
        // Avoid retaining an ordinary guard paired with its subject when neither operand
        // is a union to distribute. A replacement alone ignores the subject entirely.
        match self.0 {
            NarrowingConstraintKind::Replacement(ty) => UnionBuilder::new(db, env).add(ty).build(),
            NarrowingConstraintKind::Intersection(NarrowingOperation::Intersection(ty))
                if !subject.is_union() && !ty.is_union() =>
            {
                self.apply_uncached(db, env, subject)
            }
            _ => self.input(db, env, subject).evaluate(db),
        }
    }

    fn input(
        self,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        subject: Type<'db>,
    ) -> NarrowingInput<'db> {
        // For example, `guard_a(x) or guard_b(x)` with two TypeGuards produces
        // the same result for every incoming type. Use one cache key for them all.
        let subject = if self.form() == ConstraintForm::ReplacesSubject {
            Type::Never
        } else {
            subject
        };
        NarrowingInput::new(db, env.program(db), subject, self)
    }

    fn apply_uncached(
        &self,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        subject: Type<'db>,
    ) -> Type<'db> {
        if let NarrowingConstraintKind::Intersection(op) = self.0 {
            let mut state = PathState::new(subject);
            // Intersecting a recursive marker at its lower bound yields plain Never,
            // even when the subject and the constraint are the same marker.
            if op != NarrowingOperation::Intersection(subject) || subject.is_never() {
                state.apply(db, env, op);
            }
            return UnionType::normalize_place_types(db, env, &[state.ty]);
        }

        let mut paths = Paths::default();
        let Some(root) = paths.build(db, self, subject) else {
            return Type::Never;
        };
        Evaluation::new(&paths, UnionBuilder::new(db, env)).evaluate(db, env, root)
    }
}

/// Successive reads under the same guard often evaluate the same conjunctions,
/// including the type before narrowing. Memoize their complete ordered inputs
/// to avoid interning every intermediate intersection and union comparison.
#[salsa::interned(debug, heap_size=ruff_memory_usage::heap_size)]
struct NarrowingInput<'db> {
    #[returns(copy)]
    program: crate::Program<'db>,
    #[returns(copy)]
    subject: Type<'db>,
    #[returns(ref)]
    constraint: NarrowingConstraint<'db>,
}

impl<'db> NarrowingInput<'db> {
    #[expect(
        clippy::unnecessary_wraps,
        reason = "Salsa supplies None during cycle recovery"
    )]
    fn evaluate(self, db: &'db dyn Db) -> Type<'db> {
        fn evaluate<'db>(db: &'db dyn Db, input: NarrowingInput<'db>) -> Type<'db> {
            let env = ProgramEnvironment::from_program(input.program(db));
            input
                .constraint(db)
                .apply_uncached(db, &env, input.subject(db))
        }

        // Let the underlying relations recover cycles in the original caller.
        #[salsa::tracked(returns(copy), cycle_result=|_, _, _| None, heap_size=ruff_memory_usage::heap_size)]
        fn cached<'db>(db: &'db dyn Db, input: NarrowingInput<'db>) -> Option<Type<'db>> {
            Some(evaluate(db, input))
        }

        cached(db, self).unwrap_or_else(|| evaluate(db, self))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PathState<'db> {
    ty: Type<'db>,
    initial: bool,
}

impl<'db> PathState<'db> {
    fn new(ty: Type<'db>) -> Self {
        Self { ty, initial: true }
    }

    fn apply(
        &mut self,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        op: NarrowingOperation<'db>,
    ) {
        if self.ty.is_never() || op.ty().is_never() {
            self.ty = Type::Never;
            return;
        }
        // A singleton contributes its type directly. Longer conjunctions fold from
        // object, which can normalize the initial type (for example, a type alias).
        if self.initial {
            self.ty = IntersectionType::from_two_elements(db, env, Type::object(), self.ty);
            self.initial = false;
        }
        self.ty = op.apply(db, env, self.ty);
    }
}

/// A conjunction applies each operation at most once, even if intervening checks
/// changed the type a generic filter would see. For a given suffix, record only the
/// operations whose presence (true) or absence (false) in the prefix mattered.
#[derive(Default)]
struct Dependencies<'db>(FxHashMap<NarrowingOperation<'db>, bool>);

impl<'db> Dependencies<'db> {
    fn matches(&self, prefix: &FxOrderSet<NarrowingOperation<'db>>) -> bool {
        self.0.iter().all(|(op, seen)| prefix.contains(op) == *seen)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Trace<'db> {
    state: Option<PathState<'db>>,
    operations: Vec<NarrowingOperation<'db>>,
}

impl<'db> Trace<'db> {
    fn apply(
        self: &Rc<Self>,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        op: NarrowingOperation<'db>,
    ) -> Option<(Rc<Self>, usize)> {
        let state = match self.state {
            Some(state) if state.ty.is_never() => return None,
            Some(_) if self.operations.contains(&op) => return Some((Rc::clone(self), 0)),
            Some(mut state) => {
                state.apply(db, env, op);
                state
            }
            None => PathState::new(op.ty()),
        };
        if state.ty == Type::Never {
            return None;
        }
        let mut operations = self.operations.clone();
        operations.push(op);
        let cost = operations.len();
        Some((
            Rc::new(Self {
                state: Some(state),
                operations,
            }),
            cost,
        ))
    }
}

enum Alternatives<'a, 'db> {
    Steps(&'a [usize]),
    Shared {
        input: Rc<Trace<'db>>,
        exits: Vec<Rc<Trace<'db>>>,
    },
    /// The cache filled. Walk the body directly, remembering the exits already visited.
    Replay(Vec<Rc<Trace<'db>>>),
}

struct Fork<'a, 'db> {
    step: usize,
    state: Option<PathState<'db>>,
    alternatives: Alternatives<'a, 'db>,
    next: usize,
    suffix: Vec<usize>,
    product: Option<usize>,
    prefix: usize,
    generation: usize,
    dependencies: Dependencies<'db>,
}

impl<'db> Fork<'_, 'db> {
    /// An operation first applied inside this fork will always be present when we reach
    /// the child again, regardless of how we reached the fork.
    fn inherit(
        &mut self,
        child: &Dependencies<'db>,
        operations: &FxOrderSet<NarrowingOperation<'db>>,
    ) {
        #[expect(
            clippy::iter_over_hash_type,
            reason = "the dependency for each operation is independent of insertion order"
        )]
        for (&op, &seen) in &child.0 {
            if !seen || operations.get_index_of(&op).unwrap() < self.prefix {
                self.dependencies.0.insert(op, seen);
            }
        }
    }
}

/// Walk the paths in distribution order. A fork saves the caller's remaining
/// steps, so different uses of a shared body can return to different callers.
struct Evaluation<'a, 'db> {
    paths: &'a Paths<'db>,
    forks: Vec<Fork<'a, 'db>>,
    pending: Vec<usize>,
    state: Option<PathState<'db>>,
    /// Index of the first fork within the current product.
    product: Option<usize>,
    operations: FxOrderSet<NarrowingOperation<'db>>,

    union: UnionBuilder<'db>,
    /// Each result seen so far and the last generation in which adding it was a no-op.
    ignored_at: FxHashMap<Type<'db>, usize>,
    generation: usize,
    check_prefixes: bool,

    summaries: Outputs<'db>,
    /// Conditions under which a whole suffix leaves the current union unchanged.
    cache: FxHashMap<(usize, Option<PathState<'db>>), CachedSuffixes<'db>>,
    /// Applications observed to leave the path type unchanged, independent of the union.
    unchanged: FxHashSet<(PathState<'db>, NarrowingOperation<'db>)>,
}

#[derive(Default)]
struct CachedSuffixes<'db> {
    callers: FxHashMap<Vec<usize>, Vec<Dependencies<'db>>>,
    size: usize,
}

impl<'db> CachedSuffixes<'db> {
    fn remember(&mut self, pending: Vec<usize>, dependencies: Dependencies<'db>, limit: usize) {
        // Different callers can alternate at the same step with the same narrowed type.
        // Keep their remaining checks separately. A shared alias can have exponentially
        // many callers, so bound the total number of stored steps for this entry state.
        let cost = pending.len().max(1);
        if self.size + cost > limit && !self.callers.contains_key(pending.as_slice()) {
            self.callers.clear();
            self.size = 0;
        }
        let entries = self.callers.entry(pending).or_insert_with(|| {
            self.size += cost;
            Vec::new()
        });
        if entries.len() >= limit {
            entries.clear();
        }
        entries.push(dependencies);
    }
}

impl<'a, 'db> Evaluation<'a, 'db> {
    fn new(paths: &'a Paths<'db>, union: UnionBuilder<'db>) -> Self {
        // Allow several inputs and exits per step. This bounds optional reuse
        // in proportion to the compiled program, even for a very wide product.
        let cache_limit = paths.steps.len().saturating_mul(16);
        Self {
            paths,
            forks: Vec::new(),
            pending: Vec::new(),
            product: None,
            operations: FxOrderSet::default(),
            union,
            ignored_at: FxHashMap::default(),
            generation: 1,
            check_prefixes: false,
            summaries: Outputs::new(cache_limit),
            state: None,
            cache: FxHashMap::default(),
            unchanged: FxHashSet::default(),
        }
    }

    fn evaluate(
        mut self,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        root: usize,
    ) -> Type<'db> {
        self.pending.push(root);
        loop {
            match self.pending.pop() {
                // A TypeGuard can replace the subject with a divergent type materialized
                // at its lower bound. It satisfies `is_never()`, but the union still needs
                // the marker to resolve the cycle.
                None => {
                    if let Some(result) = self.state
                        && result.ty != Type::Never
                    {
                        self.add_result(result.ty);
                    }
                }
                Some(_) if self.state.is_some_and(|state| state.ty.is_never()) => {}
                Some(step) if self.product.is_some() && self.paths.shared.contains(&step) => {
                    // Only collapse identical exits inside a product. Separate
                    // replacement groups may contribute the same type more than once.
                    self.choose(
                        step,
                        Alternatives::Shared {
                            input: Rc::new(Trace {
                                state: self.state,
                                operations: self.operations.iter().copied().collect(),
                            }),
                            exits: Vec::new(),
                        },
                    );
                }
                Some(step) => {
                    if self.visit(db, env, step) {
                        continue;
                    }
                }
            }
            if !self.advance(db, env) {
                break;
            }
        }
        self.union.build()
    }

    /// Execute a step directly. Return whether to continue along this path.
    /// A choice needs to advance to its first alternative (or backtrack on a cache hit).
    fn visit(&mut self, db: &'db dyn Db, env: &ProgramEnvironment<'db>, step: usize) -> bool {
        match &self.paths.steps[step] {
            Step::Apply(op) => self.apply(db, env, *op),
            Step::Then(first, next) => self.pending.extend([*next, *first]),
            Step::Product(child) => {
                self.product.get_or_insert(self.forks.len());
                self.pending.push(*child);
            }
            Step::Choose(alternatives) => {
                self.choose(step, Alternatives::Steps(alternatives));
                return false;
            }
        }
        true
    }

    fn apply(
        &mut self,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        op: NarrowingOperation<'db>,
    ) {
        // The first operation supplies the subject or a replacement directly.
        let Some(state) = self.state.as_mut() else {
            self.operations.insert(op);
            self.state = Some(PathState::new(op.ty()));
            return;
        };
        let before = *state;
        let (position, fresh) = self.operations.insert_full(op);
        if fresh {
            state.apply(db, env, op);
        }

        // If applying the operation leaves the state unchanged, both histories agree
        // from here on. Learn this from actual applications so skipping a repeat never
        // triggers extra type queries.
        if self.paths.repeated.contains(&op)
            && let Some(fork) = self.forks.last_mut()
        {
            if fresh && before == *state {
                self.unchanged.insert((before, op));
            } else if (fresh || position < fork.prefix) && !self.unchanged.contains(&(before, op)) {
                fork.dependencies.0.insert(op, !fresh);
            }
        }
    }

    fn choose(&mut self, step: usize, alternatives: Alternatives<'a, 'db>) {
        if let Some(hit) = self
            .cache
            .get(&(step, self.state))
            .and_then(|entry| entry.callers.get(self.pending.as_slice()))
            .and_then(|entries| {
                entries
                    .iter()
                    .rev()
                    .find(|deps| deps.matches(&self.operations))
            })
        {
            if let Some(parent) = self.forks.last_mut() {
                parent.inherit(hit, &self.operations);
            }
            return;
        }
        if self.check_prefixes && !self.is_first(Some(step)) {
            self.invalidate();
            return;
        }
        self.forks.push(Fork {
            step,
            state: self.state,
            alternatives,
            next: 0,
            suffix: self.pending.clone(),
            product: self.product,
            prefix: self.operations.len(),
            generation: self.generation,
            dependencies: Dependencies::default(),
        });
    }

    /// Backtrack to the next alternative. A completed fork can be reused if none of its
    /// leaves could affect the current union.
    fn advance(&mut self, db: &'db dyn Db, env: &ProgramEnvironment<'db>) -> bool {
        while let Some(fork) = self.forks.last_mut() {
            self.operations.truncate(fork.prefix);
            self.product = fork.product;
            self.state = fork.state;
            self.pending.clone_from(&fork.suffix);
            match &mut fork.alternatives {
                Alternatives::Steps(steps) => {
                    if let Some(&step) = steps.get(fork.next) {
                        fork.next += 1;
                        self.pending.push(step);
                        return true;
                    }
                }
                Alternatives::Shared { input, exits } => {
                    match self.summaries.get(
                        db,
                        env,
                        self.paths,
                        fork.step,
                        Rc::clone(input),
                        exits.len(),
                    ) {
                        Ok(Some(exit)) => {
                            self.operations
                                .extend(exit.operations.iter().skip(fork.prefix).copied());
                            self.state = exit.state;
                            exits.push(exit);
                            return true;
                        }
                        Ok(None) => {}
                        Err(()) => {
                            let step = fork.step;
                            fork.alternatives = Alternatives::Replay(std::mem::take(exits));
                            if self.visit(db, env, step) {
                                return true;
                            }
                            continue;
                        }
                    }
                }
                Alternatives::Replay(_) => {}
            }
            let mut fork = self.forks.pop().unwrap();
            if fork.generation == self.generation {
                if !matches!(fork.alternatives, Alternatives::Steps(_)) {
                    self.paths.record_dependencies(
                        fork.step,
                        &self.operations,
                        &mut fork.dependencies,
                    );
                }
                if let Some(parent) = self.forks.last_mut() {
                    parent.inherit(&fork.dependencies, &self.operations);
                }
                self.cache
                    .entry((fork.step, fork.state))
                    .or_default()
                    .remember(fork.suffix, fork.dependencies, self.paths.steps.len());
            }
        }
        false
    }

    /// Find checks that an earlier alternative can follow to reach the current join.
    /// A choice can contain the join inside one of its arms. Following the active arm
    /// from the same caller proves that the earlier alternative can reach it too.
    fn steps_until(&self, suffix: &[usize], target: &[usize]) -> Option<Vec<usize>> {
        let mut remaining = suffix.to_vec();
        let mut before = Vec::new();
        let mut forks = self.forks.iter();
        // Popping a step or replacing it with its children decreases the stack
        // lexicographically. Consume a whole step unless that would pass the join.
        while remaining.as_slice() > target {
            let step = remaining.pop()?;
            if remaining.as_slice() >= target {
                before.push(step);
                continue;
            }
            match &self.paths.steps[step] {
                Step::Then(first, next) => remaining.extend([*next, *first]),
                Step::Product(child) => remaining.push(*child),
                Step::Choose(steps) => {
                    let fork = forks.find(|fork| {
                        fork.step == step
                            && fork.suffix == remaining
                            && matches!(fork.alternatives, Alternatives::Steps(_))
                    })?;
                    remaining.push(steps[fork.next - 1]);
                }
                Step::Apply(_) => return None,
            }
        }
        (remaining == target).then_some(before)
    }

    /// Every earlier path in this product first diverged at an active fork.
    /// At a join we can suppress a whole repeated prefix. At the end of a path
    /// we must also check alternatives that reached it through different suffixes.
    fn is_first(&self, step: Option<usize>) -> bool {
        let Some(product) = self.product else {
            return true;
        };
        let mut target = self.pending.clone();
        target.extend(step);

        let mut matches = PrefixMatcher::new(self.paths, &self.operations);
        let match_exits = |exits: &[Rc<Trace<'db>>]| {
            exits
                .iter()
                .filter(|exit| {
                    self.operations
                        .iter()
                        .take(exit.operations.len())
                        .eq(exit.operations.iter())
                })
                .map(|exit| exit.operations.len())
                .max()
        };

        for fork in self.forks[product..].iter().rev() {
            // If returning from this fork would pass the join, its alternatives
            // cannot have rejoined here. See `steps_until`.
            if fork.suffix < target {
                continue;
            }
            let matched = match &fork.alternatives {
                Alternatives::Steps(steps) => steps[..fork.next - 1]
                    .iter()
                    .filter_map(|&step| matches.extend(fork.prefix, step))
                    .max(),
                Alternatives::Shared { exits, .. } => match_exits(&exits[..exits.len() - 1]),
                Alternatives::Replay(exits) => match_exits(exits),
            };
            // Only walk the intervening checks if an earlier alternative matched.
            if let Some(matched) = matched
                && let Some(before) = self.steps_until(&fork.suffix, &target)
                && before
                    .into_iter()
                    .try_fold(matched, |start, step| matches.extend(start, step))
                    == Some(self.operations.len())
            {
                return false;
            }
        }
        true
    }

    /// Union normalization is sensitive to the order and multiplicity of its inputs.
    /// For example, repeating a literal in a full group can widen it. In that case we
    /// must distinguish a repeated conjunction from a distinct path with the same type.
    fn add_result(&mut self, ty: Type<'db>) {
        if let Some(last_ignored) = self.ignored_at.get_mut(&ty) {
            if *last_ignored == self.generation {
                return;
            }
            if self.union.ignores(ty) {
                *last_ignored = self.generation;
                return;
            }
            if !self.is_first(None) {
                // Even a suppressed duplicate invalidates sharing. Another prefix can
                // produce the same type with a distinct conjunction that must be added.
                self.check_prefixes = true;
                self.invalidate();
                return;
            }
        } else {
            self.ignored_at.insert(ty, 0);
        }
        self.union.add_in_place(ty);
        self.invalidate();
    }

    fn invalidate(&mut self) {
        self.generation += 1;
        self.cache.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::{Evaluation, NarrowingConstraint, NarrowingOperation, Paths, Step};
    use crate::db::tests::setup_db;
    use crate::types::set_theoretic::RecursivelyDefined;
    use crate::types::{Type, UnionBuilder, UnionType};

    #[test]
    fn shared_aliases_compile_once_across_different_callers() {
        let db = &setup_db();
        let env = db.program_environment();
        let none = Type::none(db, &env);
        let one = Type::int_literal(1);
        let mut a = NarrowingConstraint::intersection(one);
        let mut b = NarrowingConstraint::intersection(none.negate(db, &env));

        // Both aliases use the same pair from the previous level. Only 1
        // satisfies both sides, regardless of which literal the new b adds.
        for level in 2..=12 {
            let both = a.merge_constraint_and(b);
            a = both.clone();
            a.merge_constraint_or(NarrowingConstraint::intersection(none));
            a.share_for_alias(db);
            b = both;
            b.merge_constraint_or(NarrowingConstraint::intersection(Type::int_literal(level)));
            b.share_for_alias(db);
        }
        let both = a.merge_constraint_and(b);
        let mut paths = Paths::default();
        paths.build(db, &both, Type::object()).unwrap();
        // Every use of the first pair of aliases reaches the same literal check.
        let two = NarrowingOperation::Intersection(Type::int_literal(2));
        assert_eq!(
            paths
                .steps
                .iter()
                .filter(|step| matches!(step, Step::Apply(op) if *op == two))
                .count(),
            1
        );
        assert_eq!(both.apply_to(db, &env, Type::object()), one);
    }

    #[test]
    fn alternating_callers_reuse_their_own_remaining_checks() {
        let db = &setup_db();
        let env = db.program_environment();
        let one = Type::int_literal(1);
        let mut paths = Paths::default();
        let mut check = |ty| paths.push(Step::Apply(NarrowingOperation::Intersection(ty)));
        let a = check(one);
        let b = check(Type::object());
        let left = check(Type::none(db, &env).negate(db, &env));
        let right = check(Type::int_literal(0).negate(db, &env));
        let shared = paths.push(Step::Choose(vec![a, b]));
        let first = paths.push(Step::Then(shared, left));
        let second = paths.push(Step::Then(shared, right));
        let root = paths.push(Step::Choose(vec![first, second, first, second]));

        // All paths leave the union unchanged. Each caller has to check its own
        // tail for both alternatives, but only on its first visit.
        let mut evaluation = Evaluation::new(&paths, UnionBuilder::new(db, &env));
        evaluation.apply(db, &env, NarrowingOperation::Intersection(one));
        evaluation.add_result(one);
        evaluation.pending.push(root);
        let mut visits = Vec::new();
        loop {
            if let Some(step) = evaluation.pending.pop() {
                if step == left || step == right {
                    visits.push(step);
                }
                if evaluation.visit(db, &env, step) {
                    continue;
                }
            } else {
                evaluation.add_result(evaluation.state.unwrap().ty);
            }
            if !evaluation.advance(db, &env) {
                break;
            }
        }
        assert_eq!(visits, [left, left, right, right]);
    }

    #[test]
    fn duplicate_prefix_inside_a_later_choice() {
        let db = &setup_db();
        let env = db.program_environment();
        let a = NarrowingOperation::Intersection(Type::none(db, &env).negate(db, &env));
        let b = NarrowingOperation::Intersection(Type::int_literal(0).negate(db, &env));

        // In (a or b) and (a or (b and a and tail)), both paths to tail check
        // a and b, but in opposite orders. If we already checked a before the
        // first choice, the two paths reach tail with the same ordered checks.
        let mut paths = Paths::default();
        let left = paths.push(Step::Apply(a));
        let right = paths.push(Step::Apply(b));
        let first = paths.push(Step::Choose(vec![left, right]));
        let tail = paths.push(Step::Choose(vec![left, right]));
        let after_b = paths.push(Step::Then(left, tail));
        let nested = paths.push(Step::Then(right, after_b));
        let second = paths.push(Step::Choose(vec![left, nested]));
        let both = paths.push(Step::Then(first, second));
        let root = paths.push(Step::Product(both));

        let subject = NarrowingOperation::Intersection(Type::object());
        for (initial, expected) in [(subject, [true, true]), (a, [true, false])] {
            let mut evaluation = Evaluation::new(&paths, UnionBuilder::new(db, &env));
            evaluation.apply(db, &env, initial);
            evaluation.pending.push(root);
            let mut first_visits = Vec::new();
            loop {
                if let Some(step) = evaluation.pending.pop() {
                    if step == tail {
                        first_visits.push(evaluation.is_first(Some(step)));
                    } else if evaluation.visit(db, &env, step) {
                        continue;
                    }
                }
                if !evaluation.advance(db, &env) {
                    break;
                }
            }
            assert_eq!(first_visits, expected);
        }
    }

    #[test]
    fn shared_exits_preserve_order_when_the_cache_fills() {
        let db = &setup_db();
        let env = db.program_environment();
        // Fill a recursive union's literal group. Replaying even one duplicate
        // conjunction after the last exit would widen the result to int.
        let literals = [3, 1, 2, 5, 4].map(Type::int_literal);
        let mut shared = NarrowingConstraint::intersection(literals[0]);
        for ty in &literals[1..] {
            shared.merge_constraint_or(NarrowingConstraint::intersection(*ty));
        }
        shared.share_for_alias(db);
        // Nest the shared body so the evaluator caches its exits.
        let mut wrapper = shared.clone();
        wrapper.merge_constraint_or(shared);
        wrapper.share_for_alias(db);
        let mut either = wrapper.clone();
        either.merge_constraint_or(wrapper);
        let mut paths = Paths::default();
        let root = paths.build(db, &either, Type::object()).unwrap();
        assert_eq!(paths.shared.len(), 1);
        let union = UnionBuilder::new(db, &env)
            .cycle_recovery(true)
            .or_recursively_defined(RecursivelyDefined::Yes);
        let full = literals.into_iter().fold(union.clone(), UnionBuilder::add);
        let expected = full.clone().build();
        assert_ne!(full.add(literals[0]).build(), expected);
        // Exercise falling back before the first exit, between exits and after
        // all exits have been delivered.
        for limit in 0..=32 {
            let mut evaluation = Evaluation::new(&paths, union.clone());
            evaluation.summaries.limit = limit;
            assert_eq!(evaluation.evaluate(db, &env, root), expected);
        }
    }

    #[test]
    fn completed_replacements_preserve_recursive_markers() {
        let db = &setup_db();
        let env = db.program_environment();
        let marker =
            Type::divergent(salsa::plumbing::Id::from_bits(1)).bottom_materialization(db, &env);
        let replacement = NarrowingConstraint::replacement(marker);
        let mut either = replacement.clone();
        either.merge_constraint_or(replacement.clone());
        assert_eq!(either.apply_to(db, &env, Type::object()), marker);

        // An intersection after the replacement still rules out this path.
        let both =
            replacement.merge_constraint_and(NarrowingConstraint::intersection(Type::object()));
        assert_eq!(both.apply_to(db, &env, Type::object()), Type::Never);

        let same = NarrowingConstraint::intersection(marker);
        assert_eq!(same.apply_to(db, &env, marker), Type::Never);
    }

    #[test]
    fn replacement_paths_share_inputs_across_subjects() {
        let db = &setup_db();
        let env = db.program_environment();
        let one = Type::int_literal(1);
        let none = Type::none(db, &env);
        let mut either = NarrowingConstraint::replacement(one);
        either.merge_constraint_or(NarrowingConstraint::replacement(none));
        assert_eq!(
            either.clone().input(db, &env, one),
            either.clone().input(db, &env, none)
        );

        // Prepending an intersection to the same disjunction introduces a path
        // that still depends on the subject.
        let mut mixed = NarrowingConstraint::intersection(Type::object());
        mixed.merge_constraint_or(either.clone());
        assert_eq!(
            mixed.clone().apply_to(db, &env, Type::object()),
            Type::object()
        );
        assert_eq!(
            mixed.apply_to(db, &env, Type::Never),
            UnionType::from_two_elements(db, &env, one, none)
        );

        // An aliased replacement still discards earlier checks, and later
        // intersections apply to the replacement.
        either.share_for_alias(db);
        let filtered = either.merge_constraint_and(NarrowingConstraint::intersection(one));
        let prefixed =
            NarrowingConstraint::intersection(none).merge_constraint_and(filtered.clone());
        assert_eq!(
            prefixed.input(db, &env, none),
            filtered.clone().input(db, &env, one)
        );
        assert_eq!(filtered.apply_to(db, &env, none), one);
    }

    #[test]
    fn repeated_alternatives_share_the_remaining_checks() {
        let db = setup_db();
        let env = db.program_environment();
        let none = Type::none(&db, &env);
        let subject = UnionType::from_elements(
            &db,
            &env,
            [none, Type::int_literal(0), Type::int_literal(32)],
        );

        // Repeat the whole block. After narrowing to None, remembering every subset of
        // exclusions for the second block would still require exponentially many paths.
        let clause = |value| {
            let mut constraint = NarrowingConstraint::intersection(none);
            constraint.merge_constraint_or(NarrowingConstraint::intersection(
                Type::int_literal(value).negate(&db, &env),
            ));
            constraint
        };
        let mut constraint = clause(0);
        for value in (1..32).chain(0..32) {
            constraint.and_assign(clause(value));
        }
        assert_eq!(
            constraint.apply_to(&db, &env, subject),
            UnionType::from_two_elements(&db, &env, none, Type::int_literal(32)),
        );
    }

    #[test]
    fn repeated_conjunctions_reuse_the_alias() {
        let db = &setup_db();
        let env = db.program_environment();
        let a = NarrowingConstraint::intersection(Type::none(db, &env).negate(db, &env));
        let b = NarrowingConstraint::intersection(Type::int_literal(0).negate(db, &env));
        let mut ab = a.clone().merge_constraint_and(b.clone());
        ab.share_for_alias(db);
        for mut repeated in [
            ab.clone().merge_constraint_and(ab.clone()),
            a.clone().merge_constraint_and(ab.clone()),
            ab.clone().merge_constraint_and(b.clone()),
        ] {
            repeated.share_for_alias(db);
            assert_eq!(repeated, ab);
        }

        // Reusing the right operand can expose an inline conjunction. Intern it too.
        let mut abc = ab
            .clone()
            .merge_constraint_and(NarrowingConstraint::intersection(Type::object()));
        let mut nested = ab.clone().merge_constraint_and(abc.clone());
        abc.share_for_alias(db);
        nested.share_for_alias(db);
        assert_eq!(nested, abc);

        // Changing the first occurrence of an operation can change the result.
        let mut reversed = b.clone().merge_constraint_and(ab.clone());
        reversed.share_for_alias(db);
        assert_ne!(reversed, ab);

        let mut mixed = NarrowingConstraint::replacement(Type::object());
        mixed.merge_constraint_or(a.clone());
        let mut either = a;
        either.merge_constraint_or(b);
        for mut constraint in [either, mixed] {
            constraint.share_for_alias(db);
            let mut repeated = constraint.clone().merge_constraint_and(constraint.clone());
            repeated.share_for_alias(db);
            assert_ne!(repeated, constraint);
        }
    }
}
