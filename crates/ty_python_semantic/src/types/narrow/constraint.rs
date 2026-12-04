//! Boolean narrowing for a single place.
//!
//! Keep the condition as a tree until we know the subject. For example, the false branch
//! of `(x is not None and x == "a") or (x is not None and x == "b") or ...` contributes
//! `(None | ~"a") & (None | ~"b") & ...`. Distributing eagerly doubles the number of
//! conjunctions at each step, even though most paths narrow `str | None` to `None`.
//!
//! [`Paths`] links each alternative to the remaining conditions. We walk these paths in
//! the same order as the distributed conjunctions, sharing a suffix when it can't change
//! the result. Two details matter for precision. A repeated generic filter can behave
//! differently after intervening checks, and union normalization can depend on how often
//! a type occurs.

use ruff_python_ast::BoolOp;
use rustc_hash::{FxHashMap, FxHashSet};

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
    Alias(AliasedConstraint<'db>),
}

/// If two aliases both refer to the previous pair of aliases, inlining their constraints
/// doubles the tree at each level. Intern the operands so enclosing constraints can
/// clone and hash the alias without walking its subtree.
#[salsa::interned(debug, heap_size=ruff_memory_usage::heap_size)]
struct AliasedConstraint<'db> {
    #[returns(copy)]
    op: BoolOp,
    /// Cache this so checking an enclosing alias never has to walk a shared subtree.
    #[returns(copy)]
    is_pure_conjunction: bool,
    #[returns(deref)]
    operands: Box<[NarrowingConstraint<'db>]>,
}

impl get_size2::GetSize for AliasedConstraint<'_> {}

#[derive(Hash, PartialEq, Debug, Eq, Clone, get_size2::GetSize, salsa::SalsaValue)]
struct CombinedNarrowingConstraint<'db> {
    op: BoolOp,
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

    fn is_pure_conjunction(&self, db: &'db dyn Db) -> bool {
        match &self.0 {
            NarrowingConstraintKind::Intersection(_) => true,
            NarrowingConstraintKind::Replacement(_) => false,
            NarrowingConstraintKind::Alias(alias) => alias.is_pure_conjunction(db),
            NarrowingConstraintKind::Combined(combined) => {
                combined.op == BoolOp::And
                    && combined
                        .operands
                        .iter()
                        .all(|operand| operand.is_pure_conjunction(db))
            }
        }
    }

    fn operands(&self, db: &'db dyn Db) -> &[Self] {
        match &self.0 {
            NarrowingConstraintKind::Alias(alias) => alias.operands(db),
            NarrowingConstraintKind::Combined(combined) => &combined.operands,
            _ => &[],
        }
    }

    pub(super) fn share_for_alias(&mut self, db: &'db dyn Db) {
        if !matches!(self.0, NarrowingConstraintKind::Combined(_)) {
            return;
        }
        let is_pure_conjunction = self.is_pure_conjunction(db);
        while let NarrowingConstraintKind::Combined(combined) = &mut self.0 {
            if is_pure_conjunction {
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
            self.0 = NarrowingConstraintKind::Alias(AliasedConstraint::new(
                db,
                combined.op,
                is_pure_conjunction,
                std::mem::take(&mut combined.operands).into_boxed_slice(),
            ));
        }
    }

    pub(crate) fn merge_constraint_and(mut self, other: Self) -> Self {
        self.and_assign(other);
        self
    }

    pub(super) fn and_assign(&mut self, other: Self) {
        if matches!(other.0, NarrowingConstraintKind::Replacement(_)) {
            *self = other;
        } else {
            self.merge(BoolOp::And, other);
        }
    }

    pub(super) fn merge_constraint_or(&mut self, other: Self) {
        self.merge(BoolOp::Or, other);
    }

    /// Flatten left-associative runs so long conditions stay shallow. Keep the grouping
    /// of a nested right operand when it determines which replacement paths are distinct.
    fn merge(&mut self, op: BoolOp, mut other: Self) {
        // Repeating an intersection directly never changes an ordered conjunction.
        // Drop it here so successive reads can reuse the same narrowing input. Repeated
        // replacements, or intersections separated by a replacement, can still matter.
        if let NarrowingConstraintKind::Combined(left) = &mut self.0
            && left.op == op
        {
            if !matches!(other.0, NarrowingConstraintKind::Intersection(_))
                || left.operands.last() != Some(&other)
            {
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
            _ => NarrowingInput::new(db, env.program(db), subject, self).evaluate(db),
        }
    }

    fn apply_uncached(
        &self,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        subject: Type<'db>,
    ) -> Type<'db> {
        if let NarrowingConstraintKind::Intersection(op) = self.0 {
            let mut state = PathState::new(subject);
            if op != NarrowingOperation::Intersection(subject) {
                state.apply(db, env, op);
            }
            return UnionType::normalize_place_types(db, env, &[state.ty]);
        }

        let mut paths = Paths::default();
        let finish = paths.push(Step::Finish);
        if let Some(step) = paths.prepend(db, self, finish, None) {
            paths.add_start(subject, step, None);
        }
        Evaluation::new(&paths, UnionBuilder::new(db, env)).evaluate(db, env)
    }
}

/// Successive reads under the same guard often evaluate the same conjunctions,
/// including the type before narrowing. Memoize their complete ordered inputs
/// to avoid interning every intermediate intersection and union comparison.
#[salsa::interned(heap_size=ruff_memory_usage::heap_size)]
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

/// Each path represents one ordered conjunction. Alternatives point to a common suffix
/// instead of copying it. Every edge points to a lower index.
enum Step<'db> {
    Finish,
    Apply {
        op: NarrowingOperation<'db>,
        next: usize,
    },
    Choose(Vec<usize>),
}

struct Start<'db> {
    ty: Type<'db>,
    step: usize,
    /// Starts in the same product contribute each distinct conjunction only once.
    group: usize,
}

#[derive(Default)]
struct Paths<'db> {
    steps: Vec<Step<'db>>,
    starts: Vec<Start<'db>>,
    occurrences: FxHashMap<NarrowingOperation<'db>, usize>,
}

impl<'db> Paths<'db> {
    fn push(&mut self, step: Step<'db>) -> usize {
        let index = self.steps.len();
        self.steps.push(step);
        index
    }

    fn add_start(&mut self, ty: Type<'db>, step: usize, group: Option<usize>) {
        *self
            .occurrences
            .entry(NarrowingOperation::Intersection(ty))
            .or_default() += 1;
        self.starts.push(Start {
            ty,
            step,
            group: group.unwrap_or(self.starts.len()),
        });
    }

    /// Return the entry for paths that intersect the incoming type. A replacement starts
    /// its own path, ignoring everything to its left but still following the same suffix.
    ///
    /// Distributing an AND removes duplicate conjunctions within each product. In particular,
    /// for A and B, the replacements from B come first, followed by one product of all the
    /// replacements from A with the intersections from B. Keep these groups separate.
    fn prepend(
        &mut self,
        db: &'db dyn Db,
        constraint: &NarrowingConstraint<'db>,
        next: usize,
        group: Option<usize>,
    ) -> Option<usize> {
        let (op, operands) = match &constraint.0 {
            // Intersecting with Never rules out every combination of earlier alternatives.
            // Replacements to the right already have their own starts.
            NarrowingConstraintKind::Intersection(op) if op.ty().is_never() => return None,
            NarrowingConstraintKind::Intersection(op) => {
                *self.occurrences.entry(*op).or_default() += 1;
                return Some(self.push(Step::Apply { op: *op, next }));
            }
            NarrowingConstraintKind::Replacement(ty) => {
                self.add_start(*ty, next, group);
                return None;
            }
            NarrowingConstraintKind::Combined(combined) => {
                (combined.op, combined.operands.as_slice())
            }
            NarrowingConstraintKind::Alias(alias) => (alias.op(db), alias.operands(db)),
        };
        match op {
            BoolOp::And => {
                let (right, left) = operands.split_last().unwrap();
                let mut next = self.prepend(db, right, next, group)?;
                let group = group.unwrap_or(self.starts.len());
                for operand in left.iter().rev() {
                    next = self.prepend(db, operand, next, Some(group))?;
                }
                Some(next)
            }
            BoolOp::Or => {
                let alternatives = operands
                    .iter()
                    .filter_map(|operand| self.prepend(db, operand, next, group))
                    .collect::<Vec<_>>();
                match alternatives.as_slice() {
                    [] => None,
                    [only] => Some(*only),
                    _ => Some(self.push(Step::Choose(alternatives))),
                }
            }
        }
    }

    /// Only needed when repeating a result could change union normalization. Find the
    /// first path in this product with exactly the same ordered, distinct operations.
    /// Matching a path only needs the length of the prefix matched so far. An operation
    /// either repeats one in the prefix, extends it by one, or rules this path out.
    fn is_first(
        &self,
        start: usize,
        path: &[usize],
        operations: &FxOrderSet<NarrowingOperation<'db>>,
    ) -> bool {
        let root = &self.starts[start];
        let target = *path.last().unwrap();
        let mut visited = FxHashSet::default();
        for (i, other) in self.starts[..=start].iter().enumerate() {
            if other.group != root.group || other.ty != root.ty {
                continue;
            }
            let mut pending = vec![(other.step, 1, (i == start).then_some(path))];
            while let Some((index, matched, current)) = pending.pop() {
                if index < target || !visited.insert((index, matched)) {
                    continue;
                }
                let current = current.and_then(|path| path.strip_prefix(&[index]));
                if index == target && matched == operations.len() {
                    return current.is_some();
                }
                match &self.steps[index] {
                    Step::Finish => {}
                    Step::Apply { op, next } => {
                        if let Some(position) = operations.get_index_of(op)
                            && position <= matched
                        {
                            pending.push((
                                *next,
                                matched + usize::from(position == matched),
                                current,
                            ));
                        }
                    }
                    Step::Choose(alternatives) => {
                        pending.extend(
                            alternatives
                                .iter()
                                .rev()
                                .map(|&next| (next, matched, current)),
                        );
                    }
                }
            }
        }
        unreachable!("the current path matches its own operations")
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

struct Fork<'a, 'db> {
    step: usize,
    state: PathState<'db>,
    remaining: std::slice::Iter<'a, usize>,
    depth: usize,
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

/// Walk the paths in the order of the distributed conjunctions. Keep a single prefix
/// and restore it when moving to the next alternative. The stack grows with the number
/// of choices along a path, even when a flat condition contains thousands of clauses.
struct Evaluation<'a, 'db> {
    paths: &'a Paths<'db>,
    forks: Vec<Fork<'a, 'db>>,
    path: Vec<usize>,
    operations: FxOrderSet<NarrowingOperation<'db>>,

    union: UnionBuilder<'db>,
    /// Each result seen so far and the last generation in which adding it was a no-op.
    ignored_at: FxHashMap<Type<'db>, usize>,
    generation: usize,
    check_prefixes: bool,

    /// Conditions under which a whole suffix leaves the current union unchanged.
    cache: FxHashMap<(usize, PathState<'db>), Vec<Dependencies<'db>>>,
    /// Applications observed to leave the path type unchanged, independent of the union.
    unchanged: FxHashSet<(PathState<'db>, NarrowingOperation<'db>)>,
}

impl<'a, 'db> Evaluation<'a, 'db> {
    fn new(paths: &'a Paths<'db>, union: UnionBuilder<'db>) -> Self {
        Self {
            paths,
            forks: Vec::new(),
            path: Vec::new(),
            operations: FxOrderSet::default(),
            union,
            ignored_at: FxHashMap::default(),
            generation: 1,
            check_prefixes: false,
            cache: FxHashMap::default(),
            unchanged: FxHashSet::default(),
        }
    }

    fn evaluate(mut self, db: &'db dyn Db, env: &ProgramEnvironment<'db>) -> Type<'db> {
        for (start, root) in self.paths.starts.iter().enumerate() {
            self.path.clear();
            self.operations.clear();
            self.operations
                .insert(NarrowingOperation::Intersection(root.ty));
            let mut state = PathState::new(root.ty);
            let mut step = root.step;
            loop {
                self.path.push(step);
                match &self.paths.steps[step] {
                    // A TypeGuard can replace the subject with a divergent type materialized
                    // at its lower bound. It satisfies `is_never()`, but the union still needs
                    // the marker to resolve the cycle.
                    Step::Finish => {
                        if state.ty != Type::Never {
                            self.add_result(start, state.ty);
                        }
                    }
                    _ if state.ty.is_never() => {}
                    Step::Apply { op, next } => {
                        self.apply(db, env, &mut state, *op);
                        step = *next;
                        continue;
                    }
                    Step::Choose(alternatives) => self.choose(start, step, state, alternatives),
                }

                let Some(next) = self.advance() else { break };
                (step, state) = next;
            }
        }
        self.union.build()
    }

    fn apply(
        &mut self,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        state: &mut PathState<'db>,
        op: NarrowingOperation<'db>,
    ) {
        let before = *state;
        let (position, fresh) = self.operations.insert_full(op);
        if fresh {
            state.apply(db, env, op);
        }

        // If applying the operation leaves the state unchanged, both histories agree
        // from here on. Learn this from actual applications so skipping a repeat never
        // triggers extra type queries.
        if self.paths.occurrences[&op] > 1
            && let Some(fork) = self.forks.last_mut()
        {
            if fresh && before == *state {
                self.unchanged.insert((before, op));
            } else if (fresh || position < fork.prefix) && !self.unchanged.contains(&(before, op)) {
                fork.dependencies.0.insert(op, !fresh);
            }
        }
    }

    fn choose(
        &mut self,
        start: usize,
        step: usize,
        state: PathState<'db>,
        alternatives: &'a [usize],
    ) {
        if let Some(hit) = self.cache.get(&(step, state)).and_then(|entries| {
            entries
                .iter()
                .rev()
                .find(|dependencies| dependencies.matches(&self.operations))
        }) {
            if let Some(parent) = self.forks.last_mut() {
                parent.inherit(hit, &self.operations);
            }
            return;
        }

        // If duplicate results matter, waiting until the leaves to suppress duplicate
        // conjunctions could enumerate exponentially many copies of the same prefix.
        if self.check_prefixes && !self.paths.is_first(start, &self.path, &self.operations) {
            self.invalidate();
            return;
        }

        self.forks.push(Fork {
            step,
            state,
            remaining: alternatives.iter(),
            depth: self.path.len(),
            prefix: self.operations.len(),
            generation: self.generation,
            dependencies: Dependencies::default(),
        });
    }

    /// Backtrack to the next alternative. A completed fork can be reused if none of its
    /// leaves could affect the current union.
    fn advance(&mut self) -> Option<(usize, PathState<'db>)> {
        loop {
            let fork = self.forks.last_mut()?;
            self.path.truncate(fork.depth);
            self.operations.truncate(fork.prefix);
            if let Some(&next) = fork.remaining.next() {
                return Some((next, fork.state));
            }
            let fork = self.forks.pop().unwrap();
            if fork.generation == self.generation {
                if let Some(parent) = self.forks.last_mut() {
                    parent.inherit(&fork.dependencies, &self.operations);
                }
                self.cache
                    .entry((fork.step, fork.state))
                    .or_default()
                    .push(fork.dependencies);
            }
        }
    }

    /// Union normalization is sensitive to the order and multiplicity of its inputs.
    /// For example, repeating a literal in a full group can widen it. In that case we
    /// must distinguish a repeated conjunction from a distinct path with the same type.
    fn add_result(&mut self, start: usize, ty: Type<'db>) {
        if let Some(last_ignored) = self.ignored_at.get_mut(&ty) {
            if *last_ignored == self.generation {
                return;
            }
            if self.union.ignores(ty) {
                *last_ignored = self.generation;
                return;
            }
            if !self.paths.is_first(start, &self.path, &self.operations) {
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
    use super::NarrowingConstraint;
    use crate::db::tests::setup_db;
    use crate::types::{Type, UnionType};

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

        let replacement =
            NarrowingConstraint::replacement(Type::object()).merge_constraint_and(a.clone());
        let mut either = a;
        either.merge_constraint_or(b);
        for mut constraint in [either, replacement] {
            constraint.share_for_alias(db);
            let mut repeated = constraint.clone().merge_constraint_and(constraint.clone());
            repeated.share_for_alias(db);
            assert_ne!(repeated, constraint);
        }
    }
}
