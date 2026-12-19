use std::cmp::Reverse;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::iter::{IntoParallelIterator, ParallelIterator};
use ruff_db::diagnostic::Diagnostic;
use ruff_db::files::File;
use ruff_db::parsed::parsed_module;
use ruff_db::source::{is_notebook, source_text};
use ruff_python_ast as ast;
use ty_module_resolver::{KnownModule, resolve_module_confident};
use ty_python_core::{FileScopeId, ProgramFile, SemanticIndex, semantic_index};
use ty_python_semantic::types::infer_complete_scope_types;

use crate::parallel::{self, ParallelIteratorExt};
use crate::{Db, catch, should_check_semantics};

/// Start the indexes shared by classes while a one-shot check is still discovering files.
pub(super) struct ClassPrefetch {
    pending: AtomicBool,
}

impl ClassPrefetch {
    pub(super) fn new(db: &dyn Db) -> Self {
        let enabled = db.files().is_frozen()
            && rayon::current_num_threads() > 1
            && db
                .project()
                .program(db)
                .custom_stdlib_search_path(db)
                .is_none();
        Self {
            pending: AtomicBool::new(enabled),
        }
    }

    pub(super) fn discovered(&self, db: &dyn Db, file: File) {
        if !self.pending.load(Ordering::Relaxed) || is_notebook(db, file) {
            return;
        }

        // Discovery already read ordinary files to look for script tags. Look for
        // a likely top-level class. Missing one (e.g., a tab after the keyword)
        // just leaves the indexes to the regular check.
        let source = source_text(db, file);
        if !source.as_str().starts_with("class ") && !source.as_str().contains("\nclass ") {
            return;
        }

        // Try at most one file across all walkers. The flag publishes no data.
        if !self.pending.swap(false, Ordering::Relaxed) {
            return;
        }
        let db = Db::dyn_clone(db);
        rayon::spawn(move || {
            // Never propagate cancellation or a panic from a detached task.
            if let Err(error) = ruff_db::panic::catch_unwind(AssertUnwindSafe(|| {
                prefetch_class_stubs(&*db, file);
            })) {
                tracing::debug!("Skipping stub prefetch: {error}");
            }
        });
    }
}

fn prefetch_class_stubs(db: &dyn Db, file: File) {
    // Confirm the hint with the parse the check will reuse: the line might be
    // inside a string. If the check already cleared the AST, don't reparse it.
    let source = db.project().program(db).program_file(db, file);
    if !parsed_module(db, source.python_file(db))
        .try_load()
        .is_some_and(|module| module.suite().iter().any(ast::Stmt::is_class_def_stmt))
    {
        return;
    }

    // Even `class C: pass` inherits from `builtins.object`, which is decorated
    // with `typing_extensions.disjoint_base`. Binding a name in the module also
    // consults `types.ModuleType`. Build these indexes in parallel so workers
    // checking different files don't all wait for each index in turn.
    tracing::debug!(?file, "Prefetching class stubs");
    [
        KnownModule::Builtins,
        KnownModule::Types,
        KnownModule::TypingExtensions,
    ]
    .into_par_iter()
    .map_with_db(db, |db, name| {
        let program = db.project().program(db);
        if let Some(module) =
            resolve_module_confident(db, program.resolver_environment(db), &name.name())
            && let Some(stub) = module.file(db)
            && stub.path(db).is_vendored_path()
        {
            semantic_index(db, program.program_file(db, stub));
        }
    })
    .collect::<()>();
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
