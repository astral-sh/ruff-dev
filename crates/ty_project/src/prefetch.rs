mod single_file;

use std::cmp::Reverse;
use std::panic::AssertUnwindSafe;

use rayon::iter::ParallelIterator;
use ruff_db::diagnostic::Diagnostic;
use ruff_db::files::File;
use ruff_db::source::source_text;
use ty_python_core::{FileScopeId, ProgramFile, SemanticIndex, semantic_index};
use ty_python_semantic::types::infer_complete_scope_types;

use crate::parallel::{self, ParallelIteratorExt};
use crate::{Db, catch, should_check_semantics};

/// The minimum number of independent scopes within the top-level module needed
/// for a file to be eligible for prefetching.
const MIN_INNER_SCOPES: usize = 4;

pub(super) fn prefetch_scopes(
    db: &dyn Db,
    file: ProgramFile<'_>,
    single_file: bool,
) -> Result<(), Diagnostic> {
    if rayon::current_num_threads() == 1 {
        return Ok(());
    }

    let source = file.file(db);
    let prefetch = || {
        if !should_check_semantics(db, source) || source_text(db, source).read_error().is_some() {
            return Ok(());
        }

        let index = semantic_index(db, file);
        if index.prefetching_completed() {
            // Prefetching has already completed.
            return Ok(());
        }

        // Only perform prefetching if we have a sufficient number of scopes within the module.
        if index.independent_scopes().nth(MIN_INNER_SCOPES).is_some() {
            if single_file {
                single_file::prefetch_module(db, file, index)?;
            } else {
                prefetch_root(db, source, index, FileScopeId::global(), None)?;
            }
        }

        index.set_prefetching_completed();
        Ok(())
    };

    catch(db, source, AssertUnwindSafe(prefetch))?
}

fn sorted_children(index: &SemanticIndex<'_>, root: FileScopeId) -> Vec<(usize, FileScopeId)> {
    let mut children: Vec<_> = index
        .independent_child_scopes(root)
        .map(|id| {
            let places = index.place_table(id);
            (places.symbols().len() + places.members().len(), id)
        })
        .collect();
    // Start with the scopes that reference the most symbols and members.
    children.sort_by_key(|(size, _)| Reverse(*size));
    children
}

fn prefetch_root(
    db: &dyn Db,
    file: File,
    index: &SemanticIndex<'_>,
    mut root: FileScopeId,
    mut remaining_children: Option<Vec<(usize, FileScopeId)>>,
) -> Result<(), Diagnostic> {
    let children = loop {
        infer_complete_scope_types(db, index.scope_id(root));

        let children = remaining_children
            .take()
            .unwrap_or_else(|| sorted_children(index, root));

        match children.as_slice() {
            [] => return Ok(()),
            // If there is a single child scope, we can prefetch it directly on this worker.
            [(_, child)] => root = *child,
            _ => break children,
        }
    };

    // Inferring an arbitrary child before its parent can introduce cycles that
    // fail to converge. Keep the parent-first order throughout each subtree.
    parallel::schedule_in_order(children)
        .map_with_db(db, |db, (_, child)| {
            let prefetch = || prefetch_root(db, file, index, child, None);
            catch(db, file, AssertUnwindSafe(prefetch))?
        })
        .collect()
}
