use std::hash::BuildHasher;

use ruff_python_ast::name::Name;
use ty_python_core::place::PlaceTable;

use super::StaticClassLiteral;
use crate::Db;

/// Hash a name once when looking it up across several namespaces.
#[derive(Clone, Copy)]
pub(super) struct NameProbe<'a> {
    pub(super) name: &'a str,
    word: usize,
    mask: u64,
}

impl<'a> NameProbe<'a> {
    pub(super) fn new(name: &'a str) -> Self {
        let [low, high, ..] = rustc_hash::FxBuildHasher.hash_one(name).to_le_bytes();
        let hash = u16::from_le_bytes([low, high]);
        // The top three bits select a word. Two groups of six low bits select
        // positions within it so each lookup only needs to read one word.
        Self {
            name,
            word: usize::from(hash >> 13),
            mask: (1u64 << (hash % 64)) | (1u64 << ((hash >> 6) % 64)),
        }
    }
}

/// Negative lookup filter for class-body symbols and receiver writes. A
/// collision retains a candidate for the ordinary member lookup.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, salsa::SalsaValue)]
pub(in crate::types) struct NameFilter([u64; 8]);

impl get_size2::GetSize for NameFilter {}

impl NameFilter {
    pub(super) const ALL: Self = Self([u64::MAX; 8]);

    pub(super) fn from_sources(table: &PlaceTable, implicit_names: &[Name]) -> Self {
        let mut names = NameFilter::default();
        for symbol in table.symbols() {
            names.add(symbol.name());
        }
        for name in implicit_names {
            names.add(name);
        }
        names
    }

    pub(super) fn add_generated<'db>(
        &mut self,
        db: &'db dyn Db,
        owner: StaticClassLiteral<'db>,
        has_generator: bool,
        table: &PlaceTable,
    ) {
        if has_generator {
            *self = Self::ALL;
            return;
        }
        // ClassType::own_class_member can synthesize these even without a stub declaration.
        if owner.is_tuple(db) {
            for name in ["__len__", "__getitem__", "__new__"] {
                self.add(name);
            }
        }
        if owner.total_ordering(db) {
            for name in ["__le__", "__lt__", "__ge__", "__gt__"] {
                self.add(name);
            }
        }
        if table.symbol_id("__eq__").is_some() {
            self.add("__hash__");
        }
    }

    pub(in crate::types) fn add(&mut self, name: &str) {
        let probe = NameProbe::new(name);
        self.0[probe.word] |= probe.mask;
    }

    pub(super) fn union_with(&mut self, other: &Self) {
        for (word, &other) in self.0.iter_mut().zip(&other.0) {
            *word |= other;
        }
    }

    pub(in crate::types) fn may_contain_all(&self, required: &Self) -> bool {
        self.0
            .iter()
            .zip(&required.0)
            .all(|(word, &mask)| word & mask == mask)
    }

    pub(in crate::types) fn may_contain(&self, name: &str) -> bool {
        self.matches(NameProbe::new(name))
    }

    pub(super) fn matches(&self, probe: NameProbe<'_>) -> bool {
        self.0[probe.word] & probe.mask == probe.mask
    }
}
