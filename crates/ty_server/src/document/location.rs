use std::collections::hash_map::Entry;

use lsp_types::{Location, Uri};
use ruff_db::files::{File, FileRange};
use rustc_hash::FxHashMap;
use ty_ide::{NavigationTarget, ReferenceTarget};

use crate::Db;
use crate::PositionEncoding;
use crate::document::{FileRangeExt, RangeConverter, ToRangeExt};
use crate::system::file_to_uri;

pub(crate) trait ToLink {
    fn to_location(&self, db: &dyn Db, encoding: PositionEncoding) -> Option<Location>;

    fn to_link(
        &self,
        db: &dyn Db,
        src: Option<FileRange>,
        encoding: PositionEncoding,
    ) -> Option<lsp_types::LocationLink>;
}

impl ToLink for NavigationTarget {
    fn to_location(&self, db: &dyn Db, encoding: PositionEncoding) -> Option<Location> {
        navigation_location(db, encoding, self, file_to_uri)
    }

    fn to_link(
        &self,
        db: &dyn Db,
        src: Option<FileRange>,
        encoding: PositionEncoding,
    ) -> Option<lsp_types::LocationLink> {
        let file = self.file();

        // Get target_range and URI together to ensure they're consistent (same cell for notebooks)
        let target_location = self
            .full_range()
            .to_lsp_range(db, file, encoding)?
            .into_location()?;
        let target_range = target_location.range;

        // For selection_range, we can use as_local_range since we know it's in the same document/cell
        let selection_range = self
            .focus_range()
            .to_lsp_range(db, file, encoding)?
            .local_range();

        let src = src.and_then(|src| Some(src.to_lsp_range(db, encoding)?.local_range()));

        Some(lsp_types::LocationLink {
            target_uri: target_location.uri,
            target_range,
            target_selection_range: selection_range,
            origin_selection_range: src,
        })
    }
}

fn navigation_location(
    db: &dyn Db,
    encoding: PositionEncoding,
    target: &NavigationTarget,
    resolve: impl FnOnce(&dyn Db, File) -> Option<Uri>,
) -> Option<Location> {
    RangeConverter::new(db, target.file(), encoding)
        .to_lsp_range(target.focus_range(), resolve)?
        .into_location()
}

/// Converts navigation targets to locations, reusing file URIs within one request.
pub(crate) struct LocationConverter<'db> {
    db: &'db dyn Db,
    encoding: PositionEncoding,
    uris: FxHashMap<File, Uri>,
}

impl<'db> LocationConverter<'db> {
    pub(crate) fn new(db: &'db dyn Db, encoding: PositionEncoding) -> Self {
        Self {
            db,
            encoding,
            uris: FxHashMap::default(),
        }
    }

    pub(crate) fn location(&mut self, target: &NavigationTarget) -> Option<Location> {
        navigation_location(self.db, self.encoding, target, |db, file| {
            // Resolving a vendored stub checks the filesystem. Retry failed lookups.
            match self.uris.entry(file) {
                Entry::Occupied(entry) => Some(entry.get().clone()),
                Entry::Vacant(entry) => Some(entry.insert(file_to_uri(db, file)?).clone()),
            }
        })
    }
}

impl ToLink for ReferenceTarget {
    fn to_location(&self, db: &dyn Db, encoding: PositionEncoding) -> Option<Location> {
        self.file_range()
            .to_lsp_range(db, encoding)?
            .into_location()
    }

    fn to_link(
        &self,
        db: &dyn Db,
        src: Option<FileRange>,
        encoding: PositionEncoding,
    ) -> Option<lsp_types::LocationLink> {
        // Get target_range and URI together to ensure they're consistent (same cell for notebooks)
        let target_location = self
            .range()
            .to_lsp_range(db, self.file(), encoding)?
            .into_location()?;
        let target_range = target_location.range;
        let selection_range = target_range;

        let src = src.and_then(|src| Some(src.to_lsp_range(db, encoding)?.local_range()));

        Some(lsp_types::LocationLink {
            target_uri: target_location.uri,
            target_range,
            target_selection_range: selection_range,
            origin_selection_range: src,
        })
    }
}
