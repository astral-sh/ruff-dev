use std::cmp::Reverse;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicUsize, Ordering};

use rayon::iter::ParallelIterator;
use ruff_db::diagnostic::Diagnostic;
use ruff_db::files::File;
use ruff_db::source::{is_notebook, source_text};
use ty_module_resolver::{KnownModule, resolve_module_confident};
use ty_python_core::{FileScopeId, ProgramFile, SemanticIndex, semantic_index};
use ty_python_semantic::types::infer_complete_scope_types;

use crate::parallel::{self, ParallelIteratorExt};
use crate::{Db, catch, should_check_semantics};

/// Start indexing the shared stubs while a one-shot check is still discovering files.
/// Otherwise the first few workers can all block on the same cold Salsa query.
#[derive(Default)]
pub(super) struct StubPrefetch {
    bytes: AtomicUsize,
}

impl StubPrefetch {
    // Tiny checks may finish without needing most of these modules.
    const MIN_BYTES: usize = 16 * 1024;

    pub(super) fn new(db: &dyn Db) -> Option<Self> {
        (db.files().is_frozen() && rayon::current_num_threads() > 1).then(Self::default)
    }

    /// Only the walker that crosses the threshold should submit the jobs.
    fn crosses_threshold(&self, bytes: usize) -> bool {
        // Even a very large file can just contain data. Require a contribution
        // from multiple files before doing work intended to unblock their checks.
        let bytes = bytes.min(Self::MIN_BYTES / 2);
        let previous = self.bytes.fetch_add(bytes, Ordering::Relaxed);
        previous < Self::MIN_BYTES && previous + bytes >= Self::MIN_BYTES
    }

    pub(super) fn discovered(&self, db: &dyn Db, file: File) {
        if self.bytes.load(Ordering::Relaxed) >= Self::MIN_BYTES || is_notebook(db, file) {
            return;
        }

        // Discovery has already read ordinary Python files to look for script tags.
        if !self.crosses_threshold(source_text(db, file).as_str().len()) {
            return;
        }

        // Start the largest shared stubs first. These modules define built-in types
        // and the types used by signatures and platform guards throughout typeshed.
        for module in [
            KnownModule::Builtins,
            KnownModule::Os,
            KnownModule::Types,
            KnownModule::Typing,
            KnownModule::TypingExtensions,
            KnownModule::Sys,
            KnownModule::Typeshed,
            KnownModule::Enum,
            KnownModule::Inspect,
        ] {
            let db = Db::dyn_clone(db);
            rayon::spawn(move || {
                let db = &*db;
                // A detached Rayon job must not propagate a panic or cancellation.
                // The regular check will retry any query that failed here.
                if let Err(error) = ruff_db::panic::catch_unwind(AssertUnwindSafe(|| {
                    let program = db.project().program(db);
                    if let Some(module) = resolve_module_confident(
                        db,
                        program.resolver_environment(db),
                        &module.name(),
                    ) && let Some(file) = module.file(db)
                        && file.path(db).is_vendored_path()
                    {
                        // Leave overrides and all type inference to the regular check.
                        semantic_index(db, ProgramFile::new(db, file, program));
                    }
                })) {
                    tracing::debug!("Skipping prefetch of {module:?}: {error}");
                }
            });
        }
    }
}

/// The minimum number of independent scopes within the top-level module needed
/// for a file to be eligible for prefetching.
const MIN_INNER_SCOPES: usize = 4;

pub(super) fn prefetch_scopes(db: &dyn Db, file: ProgramFile<'_>) -> Result<(), Diagnostic> {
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
            prefetch_root(db, source, index, FileScopeId::global())?;
        }

        index.set_prefetching_completed();
        Ok(())
    };

    catch(db, source, AssertUnwindSafe(prefetch))?
}

fn prefetch_root(
    db: &dyn Db,
    file: File,
    index: &SemanticIndex<'_>,
    mut root: FileScopeId,
) -> Result<(), Diagnostic> {
    let mut children = loop {
        infer_complete_scope_types(db, index.scope_id(root));

        let children: Vec<_> = index
            .independent_child_scopes(root)
            .map(|id| {
                let places = index.place_table(id);
                (places.symbols().len() + places.members().len(), id)
            })
            .collect();

        match children.as_slice() {
            [] => return Ok(()),
            // If there is a single child scope, we can prefetch it directly on this worker.
            [(_, child)] => root = *child,
            _ => break children,
        }
    };

    // We estimate the "complexity" of a scope based on the number of symbols and members
    // it references, allowing us to prioritize more complex scopes during scheduling.
    children.sort_by_key(|(size, _)| Reverse(*size));

    // Prefetching child scopes recursively after the parent has completed.
    //
    // TODO: In principle, we should be able to schedule any independent scopes in the file in
    // parallel. However, inferring a child scope before its parent can lead to more complex
    // inference cycles, and, in some cases, prevent inference from converging. Note that a child
    // may run before its parent anyways due to user input from the LSP, however, we remain more
    // conservative here to avoid pathological cycles arising from the default scheduling behavior,
    // though sacrificing performance by doing so.
    parallel::schedule_in_order(children)
        .map_with_db(db, |db, (_, child)| {
            let prefetch = || prefetch_root(db, file, index, child);
            catch(db, file, AssertUnwindSafe(prefetch))?
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::StubPrefetch;
    use rayon::iter::{IntoParallelIterator, ParallelIterator};

    #[test]
    fn only_one_walker_starts_indexing_shared_stubs() {
        let prefetch = StubPrefetch::default();
        assert!(!prefetch.crosses_threshold(usize::MAX));
        assert!(!prefetch.crosses_threshold(StubPrefetch::MIN_BYTES / 2 - 1));
        assert!(!prefetch.crosses_threshold(0));

        let crossings = (0..8)
            .into_par_iter()
            .filter(|_| prefetch.crosses_threshold(1))
            .count();
        assert_eq!(crossings, 1);
        assert!(!prefetch.crosses_threshold(usize::MAX));
    }
}
