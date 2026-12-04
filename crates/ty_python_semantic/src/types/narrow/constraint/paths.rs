//! Compile the paths of a Boolean constraint without expanding shared aliases.
//!
//! Each expression has two entries. One continues narrowing the subject and the
//! other starts from replacements. Keeping them separate lets us discard checks
//! before a replacement and preserve the order of the distributed conjunctions.

use ruff_python_ast::BoolOp;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{
    AliasedConstraint, Dependencies, NarrowingConstraint, NarrowingConstraintKind,
    NarrowingOperation,
};
use crate::types::Type;
use crate::{Db, FxOrderSet};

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
    fn push(&mut self, step: Step<'db>) -> usize {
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
        let mut counts = vec![0u8; self.steps.len()];
        counts[root] = 1;
        let mut seen = FxHashSet::default();
        for (index, step) in self.steps.iter().enumerate().rev() {
            let count = counts[index];
            if count == 0 {
                continue;
            }
            let mut visit = |child: usize| counts[child] = counts[child].saturating_add(count);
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

    /// Find the checks between a fork's return and a later join. A sequence
    /// can put its right operand on the stack or have already reached it.
    /// If the paths have yet to rejoin, defer duplicate detection until later.
    pub(super) fn steps_until(&self, suffix: &[usize], target: &[usize]) -> Option<Vec<usize>> {
        let mut remaining = suffix.to_vec();
        let mut before = Vec::new();
        while remaining != target {
            let step = remaining.pop()?;
            if remaining == target || !target.starts_with(&remaining) {
                before.push(step);
                continue;
            }
            let Step::Then(first, next) = self.steps[step] else {
                return None;
            };
            remaining.extend([next, first]);
        }
        Some(before)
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
            NarrowingConstraintKind::Alias(alias) => {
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

/// A shared body can have exponentially many callers and exponentially many
/// exits. Ask for one distinct exit at a time, in distribution order. A second
/// caller can reuse even the first exit before the first caller has finished.
///
/// We use the same traversal for two questions. During evaluation an exit is a
/// narrowed type and its ordered checks. When looking for a duplicate it is the
/// length of the prefix matched by those checks.
pub(super) struct Outputs<T> {
    entries: FxHashMap<(usize, T), Progress<T>>,
    size: usize,
}

impl<T> Default for Outputs<T> {
    fn default() -> Self {
        Self {
            entries: FxHashMap::default(),
            size: 0,
        }
    }
}

struct Progress<T> {
    exits: FxOrderSet<T>,
    // For a choice, the alternative and its next exit. For a sequence, the
    // left exit and the next right exit for that input. None means exhausted.
    next: Option<(usize, usize)>,
}

enum Request<T> {
    Yield(T),
    Next,
    Done,
    Need(usize, T, usize),
}

impl<T: Clone + Eq + std::hash::Hash> Outputs<T> {
    /// A limit bounds optional caching only. If we run out of space, the caller
    /// can always walk the original steps directly. Charge each entry and each
    /// distinct exit once. The operation also reports any extra storage it owns,
    /// such as a new list of checks. Forwarding the same exit costs no extra list.
    pub(super) fn get<'db>(
        &mut self,
        paths: &Paths<'db>,
        step: usize,
        input: T,
        index: usize,
        limit: usize,
        mut apply: impl FnMut(&T, NarrowingOperation<'db>) -> Option<(T, usize)>,
    ) -> Result<Option<T>, ()> {
        let mut pending = vec![(step, input, index)];
        while let Some((step, input, index)) = pending.last() {
            let key = (*step, input.clone());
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
            if self.size > limit {
                self.entries.clear();
                self.size = 0;
                return Err(());
            }

            let child = |id, input: &T, index| {
                if let Some(entry) = self.entries.get(&(id, input.clone())) {
                    if let Some(output) = entry.exits.get_index(index) {
                        return Request::Yield(output.clone());
                    }
                    if entry.next.is_none() {
                        return Request::Done;
                    }
                }
                Request::Need(id, input.clone(), index)
            };
            let step = &paths.steps[*step];
            let request = match step {
                Step::Apply(op) => match apply(input, *op) {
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
