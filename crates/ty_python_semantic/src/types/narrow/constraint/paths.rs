//! Compile the paths of a Boolean constraint without expanding shared aliases.
//!
//! Each expression has two entries. One continues narrowing the subject and the
//! other starts from replacements. Keeping them separate lets us discard checks
//! before a replacement and preserve the order of the distributed conjunctions.

use std::rc::Rc;

use ruff_python_ast::BoolOp;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{
    AliasedConstraint, Dependencies, NarrowingConstraint, NarrowingConstraintKind,
    NarrowingOperation, Trace,
};
use crate::types::Type;
use crate::{Db, FxOrderSet, ProgramEnvironment};

/// Every edge points to a smaller index. The first operation on a path supplies
/// its starting type. Each subsequent operation narrows that type.
pub(super) enum Step<'db> {
    Apply(NarrowingOperation<'db>),
    Then(usize, usize),
    Choose(Vec<usize>),
    /// Each distinct conjunction contributes once within the outermost product.
    Product(usize),
}

#[derive(Clone, Copy, Default)]
struct Branches {
    /// Paths that continue narrowing the incoming type.
    intersections: Option<usize>,
    /// Paths that start from a replacement instead.
    replacements: Option<usize>,
}

#[derive(Default)]
pub(super) struct Paths<'db> {
    pub(super) steps: Vec<Step<'db>>,
    aliases: FxHashMap<AliasedConstraint<'db>, Branches>,
    pub(super) shared: FxHashSet<usize>,
    pub(super) repeated: FxHashSet<NarrowingOperation<'db>>,
}

impl<'db> Paths<'db> {
    pub(super) fn push(&mut self, step: Step<'db>) -> usize {
        let index = self.steps.len();
        self.steps.push(step);
        index
    }

    fn choose(&mut self, mut alternatives: Vec<usize>) -> Option<usize> {
        match alternatives.len() {
            0 | 1 => alternatives.pop(),
            _ => Some(self.push(Step::Choose(alternatives))),
        }
    }

    pub(super) fn build(
        &mut self,
        db: &'db dyn Db,
        constraint: &NarrowingConstraint<'db>,
        subject: Type<'db>,
    ) -> Option<usize> {
        let branches = self.compile(db, constraint);
        let incoming = branches.intersections.map(|checks| {
            let start = self.push(Step::Apply(NarrowingOperation::Intersection(subject)));
            let path = self.push(Step::Then(start, checks));
            self.push(Step::Product(path))
        });
        let root = self.choose(branches.replacements.into_iter().chain(incoming).collect())?;

        // Edges point to earlier steps. Propagate multiplicity once, even when there
        // are exponentially many ways to reach an operation through shared aliases.
        let mut visits = vec![(0u8, false); self.steps.len()];
        visits[root].0 = 1;
        let mut seen = FxHashSet::default();
        for (index, step) in self.steps.iter().enumerate().rev() {
            let (count, nested) = visits[index];
            if count == 0 {
                continue;
            }
            // Walk the outermost shared bodies directly so the evaluator can learn
            // which repeated checks actually affect the narrowed type. Cache exits
            // for nested sharing, where inlining could expand an exponential tree.
            let shared = self.shared.contains(&index);
            if shared && !nested {
                self.shared.remove(&index);
            }
            let mut visit = |child: usize| {
                let (uses, inside_shared) = &mut visits[child];
                *uses = uses.saturating_add(count);
                *inside_shared |= nested || shared;
            };
            let op = match step {
                Step::Then(left, right) => {
                    visit(*left);
                    visit(*right);
                    continue;
                }
                Step::Choose(alternatives) => {
                    alternatives.iter().copied().for_each(visit);
                    continue;
                }
                Step::Product(child) => {
                    visit(*child);
                    continue;
                }
                Step::Apply(op) => *op,
            };
            if count > 1 || !seen.insert(op) {
                self.repeated.insert(op);
            }
        }
        Some(root)
    }

    pub(super) fn record_dependencies(
        &self,
        step: usize,
        operations: &FxOrderSet<NarrowingOperation<'db>>,
        dependencies: &mut Dependencies<'db>,
    ) {
        // A cached exit bypasses individual applications. Include the
        // checks in this body when reusing this fork or its parents.
        let mut pending = vec![step];
        let mut seen = FxHashSet::default();
        while let Some(step) = pending.pop() {
            if !seen.insert(step) {
                continue;
            }
            match &self.steps[step] {
                Step::Apply(op) => {
                    if self.repeated.contains(op) {
                        dependencies.0.insert(*op, operations.contains(op));
                    }
                }
                Step::Then(left, right) => pending.extend([*left, *right]),
                Step::Choose(steps) => pending.extend(steps),
                Step::Product(child) => pending.push(*child),
            }
        }
    }

    fn compile(&mut self, db: &'db dyn Db, constraint: &NarrowingConstraint<'db>) -> Branches {
        match &constraint.0 {
            NarrowingConstraintKind::Intersection(op) => Branches {
                intersections: (!op.ty().is_never()).then(|| self.push(Step::Apply(*op))),
                replacements: None,
            },
            NarrowingConstraintKind::Replacement(ty) => Branches {
                intersections: None,
                replacements: Some(self.push(Step::Apply(NarrowingOperation::Intersection(*ty)))),
            },
            NarrowingConstraintKind::Combined(combined) => {
                self.combine(db, combined.op, &combined.operands)
            }
            NarrowingConstraintKind::Alias(alias, _) => {
                if let Some(&branches) = self.aliases.get(alias) {
                    self.shared.extend(branches.intersections);
                    self.shared.extend(branches.replacements);
                    return branches;
                }
                let branches = self.combine(db, alias.op(db), alias.operands(db));
                self.aliases.insert(*alias, branches);
                branches
            }
        }
    }

    fn combine(
        &mut self,
        db: &'db dyn Db,
        op: BoolOp,
        operands: &[NarrowingConstraint<'db>],
    ) -> Branches {
        match op {
            BoolOp::Or => {
                let mut intersections = Vec::new();
                let mut replacements = Vec::new();
                for operand in operands {
                    let branches = self.compile(db, operand);
                    intersections.extend(branches.intersections);
                    replacements.extend(branches.replacements);
                }
                Branches {
                    intersections: self.choose(intersections),
                    replacements: self.choose(replacements),
                }
            }
            BoolOp::And => {
                // A replacement discards all checks to its left. Visit right-hand
                // replacements first, then form one product of all earlier replacements
                // with the intersections to their right. If no intersection survives,
                // nothing further to the left can contribute.
                let (right, left) = operands.split_last().unwrap();
                let mut branches = self.compile(db, right);
                let mut earlier = Vec::new();
                for operand in left.iter().rev() {
                    let Some(next) = branches.intersections else {
                        break;
                    };
                    let left = self.compile(db, operand);
                    if let Some(start) = left.replacements {
                        earlier.push(self.push(Step::Then(start, next)));
                    }
                    branches.intersections = left
                        .intersections
                        .map(|first| self.push(Step::Then(first, next)));
                }
                if let Some(product) = self.choose(earlier) {
                    let product = self.push(Step::Product(product));
                    branches.replacements = Some(match branches.replacements {
                        Some(right) => self.push(Step::Choose(vec![right, product])),
                        None => product,
                    });
                }
                branches
            }
        }
    }
}

/// Match earlier paths against the ordered checks on the current path.
///
/// A check can repeat an operation in the matched prefix or consume the next
/// operation. If it succeeds at a given length, it also succeeds at every
/// greater length and gets at least as far. So after each choice we can continue
/// from just the longest match, even inside a shared alias.
pub(super) struct PrefixMatcher<'a, 'db> {
    steps: &'a [Step<'db>],
    operations: &'a FxOrderSet<NarrowingOperation<'db>>,
    longest: FxHashMap<(usize, usize), Option<usize>>,
    pending: Vec<Match<'a>>,
}

enum Match<'a> {
    Visit(usize, usize),
    Then(usize),
    // Remaining alternatives, their common starting position and the best end so far.
    Choose(&'a [usize], usize, Option<usize>),
    Save(usize, usize),
}

impl<'a, 'db> PrefixMatcher<'a, 'db> {
    pub(super) fn new(
        paths: &'a Paths<'db>,
        operations: &'a FxOrderSet<NarrowingOperation<'db>>,
    ) -> Self {
        Self {
            steps: &paths.steps,
            operations,
            longest: FxHashMap::default(),
            pending: Vec::new(),
        }
    }

    fn advance(&self, matched: usize, op: NarrowingOperation<'db>) -> Option<usize> {
        let position = self.operations.get_index_of(&op)?;
        (position <= matched).then_some(matched + usize::from(position == matched))
    }

    pub(super) fn extend(&mut self, mut matched: usize, mut step: usize) -> Option<usize> {
        // Walk short sequences without allocating. Callers of a longer shared
        // sequence can still reuse its tail.
        for _ in 0..8 {
            match self.steps[step] {
                Step::Apply(op) => return self.advance(matched, op),
                Step::Then(first, next) => {
                    let Step::Apply(op) = self.steps[first] else {
                        break;
                    };
                    matched = self.advance(matched, op)?;
                    step = next;
                }
                _ => break,
            }
        }

        // `end` holds the longest match returned by the last completed child.
        // Keep the stack explicit because sequences can be arbitrarily long.
        let mut end = None;
        self.pending.push(Match::Visit(step, matched));
        while let Some(frame) = self.pending.pop() {
            match frame {
                Match::Visit(step, start) => {
                    if let Some(&cached) = self.longest.get(&(step, start)) {
                        end = cached;
                        continue;
                    }
                    match &self.steps[step] {
                        Step::Apply(op) => end = self.advance(start, *op),
                        Step::Product(child) => self.pending.push(Match::Visit(*child, start)),
                        Step::Then(first, next) => self.pending.extend([
                            Match::Save(step, start),
                            Match::Then(*next),
                            Match::Visit(*first, start),
                        ]),
                        Step::Choose(remaining) => {
                            end = None;
                            self.pending.extend([
                                Match::Save(step, start),
                                Match::Choose(remaining, start, None),
                            ]);
                        }
                    }
                }
                Match::Then(next) => {
                    if let Some(start) = end {
                        self.pending.push(Match::Visit(next, start));
                    }
                }
                Match::Choose(remaining, start, best) => {
                    end = end.max(best);
                    if end != Some(self.operations.len())
                        && let Some((&next, remaining)) = remaining.split_first()
                    {
                        self.pending.extend([
                            Match::Choose(remaining, start, end),
                            Match::Visit(next, start),
                        ]);
                    }
                }
                Match::Save(step, start) => {
                    self.longest.insert((step, start), end);
                }
            }
        }
        end
    }
}

/// A shared body can have exponentially many callers and exponentially many
/// exits. Ask for one distinct exit at a time, in distribution order. A second
/// caller can reuse even the first exit before the first caller has finished.
pub(super) struct Outputs<'db> {
    entries: FxHashMap<(usize, Rc<Trace<'db>>), Progress<'db>>,
    size: usize,
    pub(super) limit: usize,
}

struct Progress<'db> {
    exits: FxOrderSet<Rc<Trace<'db>>>,
    // For a choice, the alternative and its next exit. For a sequence, the
    // left exit and the next right exit for that input. None means exhausted.
    next: Option<(usize, usize)>,
}

enum Request<'db> {
    Yield(Rc<Trace<'db>>),
    Next,
    Done,
    Need(usize, Rc<Trace<'db>>, usize),
}

impl<'db> Outputs<'db> {
    pub(super) fn new(limit: usize) -> Self {
        Self {
            entries: FxHashMap::default(),
            size: 0,
            limit,
        }
    }

    /// A limit bounds optional caching only. If we run out of space, the caller
    /// can always walk the original steps directly. Charge each entry and each
    /// distinct exit once. The operation also reports any extra storage it owns,
    /// such as a new list of checks. Forwarding the same exit costs no extra list.
    pub(super) fn get(
        &mut self,
        db: &'db dyn Db,
        env: &ProgramEnvironment<'db>,
        paths: &Paths<'db>,
        step: usize,
        input: Rc<Trace<'db>>,
        index: usize,
    ) -> Result<Option<Rc<Trace<'db>>>, ()> {
        let mut pending = vec![(step, input, index)];
        while let Some((step, input, index)) = pending.last() {
            let key = (*step, Rc::clone(input));
            let entry = self.entries.entry(key.clone()).or_insert_with(|| {
                self.size += 1;
                Progress {
                    exits: FxOrderSet::default(),
                    next: Some((0, 0)),
                }
            });
            let Some((left, right)) = entry.next.filter(|_| *index >= entry.exits.len()) else {
                let result = entry.exits.get_index(*index).cloned();
                pending.pop();
                if pending.is_empty() {
                    return Ok(result);
                }
                continue;
            };
            if self.size > self.limit {
                self.entries.clear();
                self.size = 0;
                return Err(());
            }

            let child = |id, input: &Rc<Trace<'db>>, index| {
                if let Some(entry) = self.entries.get(&(id, Rc::clone(input))) {
                    if let Some(output) = entry.exits.get_index(index) {
                        return Request::Yield(Rc::clone(output));
                    }
                    if entry.next.is_none() {
                        return Request::Done;
                    }
                }
                Request::Need(id, Rc::clone(input), index)
            };
            let step = &paths.steps[*step];
            let request = match step {
                Step::Apply(op) => match input.apply(db, env, *op) {
                    Some((output, cost)) => {
                        self.size += cost;
                        Request::Yield(output)
                    }
                    None => Request::Done,
                },
                Step::Product(child_id) => child(*child_id, input, right),
                Step::Choose(alternatives) => match alternatives.get(left) {
                    None => Request::Done,
                    Some(&id) => match child(id, input, right) {
                        Request::Done => Request::Next,
                        other => other,
                    },
                },
                Step::Then(first, next) => match child(*first, input, left) {
                    Request::Yield(mid) => match child(*next, &mid, right) {
                        Request::Done => Request::Next,
                        other => other,
                    },
                    other => other,
                },
            };
            let entry = self.entries.get_mut(&key).unwrap();
            match request {
                Request::Need(id, input, index) => pending.push((id, input, index)),
                Request::Done => entry.next = None,
                Request::Next => entry.next = Some((left + 1, 0)),
                Request::Yield(output) => {
                    self.size += usize::from(entry.exits.insert(output));
                    entry.next = (!matches!(step, Step::Apply(_))).then_some((left, right + 1));
                }
            }
        }
        unreachable!("the root request returns its result")
    }
}

#[cfg(test)]
mod tests {
    use super::{NarrowingOperation, Paths, PrefixMatcher, Step};
    use crate::types::Type;

    #[test]
    fn longest_prefix_through_a_shared_choice() {
        let mut paths = Paths::default();
        let checks = [1, 2, 3].map(|n| NarrowingOperation::Intersection(Type::int_literal(n)));
        let [a, b, c] = checks.map(|op| paths.push(Step::Apply(op)));
        let either = paths.push(Step::Choose(vec![b, a]));
        let once = paths.push(Step::Then(either, c));
        let twice = paths.push(Step::Then(either, once));

        // To match a, b, c we must choose a at the first visit to (b or a).
        // At the second visit both arms match. Only b advances far enough to
        // match c, even though a is the last arm we try.
        let operations = checks.into_iter().collect();
        let mut matcher = PrefixMatcher::new(&paths, &operations);
        assert_eq!(matcher.extend(0, once), None);
        assert_eq!(matcher.extend(0, twice), Some(3));
    }
}
