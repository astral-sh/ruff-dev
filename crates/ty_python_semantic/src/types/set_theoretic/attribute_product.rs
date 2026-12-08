use itertools::Itertools;
use rustc_hash::FxHashSet;

use super::{IntersectionType, NegativeIntersectionElements};
use crate::place::builtins_module_scope;
use crate::types::{ClassType, Type};
use crate::{Db, FxOrderSet, Program, ProgramEnvironment};

/// An ordered union of intersections formed by independent choices of excluded attributes.
///
/// The first intersection fixes the order of all required and excluded attributes. Each
/// axis varies one exclusion, with the last axis varying fastest. Together these fields
/// identify the union by its arms, regardless of the path that produced them.
#[salsa::interned(debug, heap_size=ruff_memory_usage::heap_size)]
pub struct AttributeProduct<'db> {
    #[returns(copy)]
    pub(in crate::types) first: IntersectionType<'db>,
    #[returns(deref)]
    axes: Box<[AttributeAxis<'db>]>,
}

impl get_size2::GetSize for AttributeProduct<'_> {}

#[derive(Debug, Clone, PartialEq, Eq, Hash, get_size2::GetSize, salsa::SalsaValue)]
pub struct AttributeAxis<'db> {
    negative_index: usize,
    choices: Box<[Type<'db>]>,
}

impl<'db> AttributeProduct<'db> {
    /// Extend a product with the alternatives for each guard in source order.
    pub(crate) fn from_groups(
        db: &'db dyn Db,
        base: Option<Self>,
        groups: impl Iterator<Item = Option<Box<[Type<'db>]>>>,
    ) -> Option<Self> {
        if let Some(base) = base {
            return base.extend(db, groups.collect::<Option<Box<[_]>>>()?);
        }
        Self::build(db, None, groups)
    }

    fn build(
        db: &'db dyn Db,
        base: Option<Self>,
        groups: impl Iterator<Item = Option<Box<[Type<'db>]>>>,
    ) -> Option<Self> {
        let mut positive = FxOrderSet::default();
        let mut negative = NegativeIntersectionElements::default();
        let mut names = FxHashSet::default();
        if let Some(base) = base {
            positive.clone_from(base.first(db).positive(db));
            negative = base.first(db).negative(db).clone();
            for term in base.attributes(db) {
                names.insert(term.tested_attribute_name(db)?);
            }
        }

        let mut axes = Vec::new();
        for group in groups {
            let mut choices = group?;
            if let [term @ Type::ProtocolInstance(_)] = &*choices {
                if !names.insert(term.tested_attribute_name(db)?) {
                    return None;
                }
                positive.insert(*term);
                continue;
            }
            for term in &mut choices {
                let (attribute, name) = term.excluded_attribute(db)?;
                if !names.insert(name) {
                    return None;
                }
                *term = attribute;
            }
            let negative_index = negative.len();
            negative.insert(*choices.first()?);
            if choices.len() > 1 {
                axes.push(AttributeAxis {
                    negative_index,
                    choices,
                });
            }
        }
        // Each conjunction distributes over the base union, whose arms vary fastest.
        if let Some(base) = base {
            axes.extend_from_slice(base.axes(db));
        }
        if axes.is_empty() {
            return None;
        }
        positive.shrink_to_fit();
        negative.shrink_to_fit();
        let first = IntersectionType::new(db, positive, negative);
        Some(Self::new(db, first, axes.into_boxed_slice()))
    }

    /// Recover the same product whether narrowing or a union builder produced its arms.
    pub(super) fn from_elements(db: &'db dyn Db, elements: &[Type<'db>]) -> Option<Self> {
        let &[Type::Intersection(first), Type::Intersection(_), ..] = elements else {
            return None;
        };
        if first.negative(db).is_empty() {
            return None;
        }
        let mut names = FxHashSet::default();
        for term in first.iter_negative(db).chain(first.iter_positive(db)) {
            if !names.insert(term.tested_attribute_name(db)?) {
                return None;
            }
        }

        // The first `stride` arms already form a product. Each choice of the next
        // slower axis repeats that block with just one negative column changed.
        let mut axes: Vec<AttributeAxis<'db>> = Vec::new();
        let mut stride = 1;
        while let Some(next) = elements.get(stride) {
            let (negative_index, (initial, _)) = first
                .iter_negative(db)
                .zip(next.as_intersection()?.iter_negative(db))
                .find_position(|(a, b)| a != b)?;
            if axes
                .iter()
                .any(|axis| axis.negative_index == negative_index)
            {
                return None;
            }
            let mut choices = vec![initial];
            for block in elements[stride..].chunks(stride) {
                let choice = block[0]
                    .as_intersection()?
                    .iter_negative(db)
                    .nth(negative_index)?;
                if choice == initial {
                    break;
                }
                if block.len() != stride || !names.insert(choice.tested_attribute_name(db)?) {
                    return None;
                }
                for (template, arm) in elements.iter().zip(block) {
                    let arm = arm.as_intersection()?;
                    let expected = template
                        .as_intersection()?
                        .iter_negative(db)
                        .enumerate()
                        .map(|(i, term)| if i == negative_index { choice } else { term });
                    if arm.positive(db) != first.positive(db) || !expected.eq(arm.iter_negative(db))
                    {
                        return None;
                    }
                }
                choices.push(choice);
            }
            stride *= choices.len();
            axes.push(AttributeAxis {
                negative_index,
                choices: choices.into_boxed_slice(),
            });
        }
        axes.reverse();
        Some(Self::new(db, first, axes.into_boxed_slice()))
    }

    pub(crate) fn attributes(self, db: &'db dyn Db) -> impl Iterator<Item = Type<'db>> {
        let first = self.first(db);
        first
            .iter_positive(db)
            .chain(first.iter_negative(db))
            .chain(
                self.axes(db)
                    .iter()
                    .flat_map(|axis| axis.choices[1..].iter().copied()),
            )
    }

    /// The number of arms, if it fits in a `usize`.
    pub(crate) fn checked_len(self, db: &'db dyn Db) -> Option<usize> {
        self.axes(db)
            .iter()
            .try_fold(1usize, |n, axis| n.checked_mul(axis.choices.len()))
    }

    /// Construct arms in union order as they are requested.
    pub(crate) fn iter(self, db: &'db dyn salsa::Database) -> impl Iterator<Item = Type<'db>> {
        let first = self.first(db);
        let axes = self.axes(db);
        let mut terms: Vec<_> = first.negative(db).iter().copied().collect();
        axes.iter()
            .map(|axis| axis.choices.iter().copied())
            .multi_cartesian_product()
            .map(move |choices| {
                // Interning the arms can take exponential time without fetching a tracked query.
                db.unwind_if_revision_cancelled();
                for (axis, choice) in axes.iter().zip(choices) {
                    terms[axis.negative_index] = choice;
                }
                let mut negative = NegativeIntersectionElements::default();
                for &term in &terms {
                    negative.insert(term);
                }
                negative.shrink_to_fit();
                Type::Intersection(IntersectionType::new(
                    db,
                    first.positive(db).clone(),
                    negative,
                ))
            })
    }
}

#[salsa::tracked]
impl<'db> AttributeProduct<'db> {
    /// Reads under the same guard share the base and incoming groups. Check
    /// for overlapping names and copy the base's columns only on a cache miss.
    #[salsa::tracked(returns(copy), heap_size=ruff_memory_usage::heap_size)]
    fn extend(self, db: &'db dyn Db, groups: Box<[Box<[Type<'db>]>]>) -> Option<Self> {
        Self::build(db, Some(self), groups.into_iter().map(Some))
    }

    /// The representation depends only on the terms. Skipping normalization additionally
    /// requires that subclasses of `object` can independently supply or omit each attribute.
    #[salsa::tracked(returns(copy), cycle_result=|_, _, _, _| false, heap_size=ruff_memory_usage::heap_size)]
    pub(crate) fn is_independent(self, db: &'db dyn Db, program: Program<'db>) -> bool {
        let env = ProgramEnvironment::from_program(program);
        // In custom builtins, a member's availability on `object` can itself
        // depend on the narrowing we are evaluating, even through its metaclass.
        if !builtins_module_scope(db, &env)
            .is_some_and(|scope| scope.file(db).path(db).is_vendored_path())
        {
            return false;
        }
        let Some(object) = ClassType::object(db, &env).static_class_literal(db) else {
            return false;
        };
        if object.is_final(db) {
            return false;
        }
        self.attributes(db).all(|term| {
            term.tested_attribute_name(db)
                .is_some_and(|name| Type::object().member(db, &env, name).place.is_undefined())
        })
    }

    #[salsa::tracked(returns(deref), heap_size=ruff_memory_usage::heap_size)]
    pub(super) fn elements(self, db: &'db dyn salsa::Database) -> Box<[Type<'db>]> {
        // Grow incrementally because the Cartesian product's size hint can exceed
        // the maximum allocation size even for a short sequence of guards.
        let mut arms = Vec::new();
        for arm in self.iter(db) {
            arms.push(arm);
        }
        arms.into_boxed_slice()
    }
}

#[cfg(test)]
mod tests {
    use ruff_db::testing::find_will_execute_event_by_name;

    use super::{AttributeProduct, Type};
    use crate::db::tests::setup_db;
    use crate::types::UnionType;
    use crate::types::set_theoretic::IntersectionBuilder;

    #[test]
    fn editor_queries_skip_full_expansion() {
        let db = setup_db();
        let env = db.program_environment();
        let attribute =
            |name| Type::protocol_with_readonly_members(&db, &env, [(name, Type::object())]);
        let required = attribute("required");
        let exclude = |name| attribute(name).negate(&db, &env);
        let groups = [["a", "b"], ["c", "d"], ["e", "f"]]
            .into_iter()
            .map(|pair| Some(pair.map(exclude).into()))
            .chain([Some([required].into())]);
        let product = AttributeProduct::from_groups(&db, None, groups).unwrap();
        let ty = Type::Union(UnionType::from_attribute_product(&db, product));
        assert!(!Type::object().is_assignable_to(&db, &env, ty));
        assert!(!ty.is_awaitable(&db));
        assert!(ty.member(&db, &env, "a").place.is_undefined());
        assert_eq!(
            ty.member(&db, &env, "required")
                .place
                .ignore_possibly_undefined(),
            Some(Type::object())
        );
        assert!(!ty.has_generic_instance_attribute(&db, &env, "required"));
        assert_eq!(
            crate::types::list_members::all_members(&db, &env, ty),
            crate::types::list_members::all_members(&db, &env, required)
        );
        let display = ty.display(&db, &env).to_string();
        assert!(
            display.ends_with("... omitted 5 union elements"),
            "{display}"
        );
        let tuple = Type::heterogeneous_tuple(&db, &env, [ty, Type::int_literal(0)]);
        assert_eq!(
            tuple.display(&db, &env).to_string(),
            format!("tuple[{display}, Literal[0]]")
        );
        let expanded = || {
            let events = db.clone().take_salsa_events();
            find_will_execute_event_by_name(
                &db,
                "AttributeProduct < 'db >::elements_",
                None,
                &events,
            )
            .is_some()
        };
        assert!(!expanded());
        let full = ty.display(&db, &env).preserve_long_unions().to_string();
        assert!(!full.contains("omitted"), "{full}");
        assert!(expanded());
    }

    #[test]
    fn eager_recognition_preserves_checkpoint_order() {
        let db = setup_db();
        let env = db.program_environment();
        let attribute =
            |name| Type::protocol_with_readonly_members(&db, &env, [(name, Type::object())]);
        let required = attribute("required");
        let [no_a, no_b, no_c, absent, no_d, no_e] =
            ["a", "b", "c", "absent", "d", "e"].map(|name| attribute(name).negate(&db, &env));

        let before = [Some([required].into()), Some([no_a, no_b, no_c].into())];
        let base = AttributeProduct::from_groups(&db, None, before.into_iter()).unwrap();
        let after = [Some([absent].into()), Some([no_d, no_e].into())];
        let product = AttributeProduct::from_groups(&db, Some(base), after.into_iter()).unwrap();

        // Each choice after the checkpoint distributes over all three base arms.
        let mut arms = [
            (no_a, no_d),
            (no_b, no_d),
            (no_c, no_d),
            (no_a, no_e),
            (no_b, no_e),
            (no_c, no_e),
        ]
        .map(|(left, right)| {
            IntersectionBuilder::new(&db, &env)
                .positive_elements([required, left, absent, right])
                .build()
        });
        assert_eq!(product.elements(&db), arms);
        assert_eq!(AttributeProduct::from_elements(&db, &arms), Some(product));

        assert!(AttributeProduct::from_elements(&db, &arms[..5]).is_none());
        arms.swap(4, 5);
        assert!(AttributeProduct::from_elements(&db, &arms).is_none());
    }
}
