use std::cmp::Reverse;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicUsize, Ordering};

use rayon::iter::ParallelIterator;
use ruff_db::diagnostic::Diagnostic;
use ruff_db::files::File;
use ruff_db::parsed::parsed_module;
use ruff_db::source::{is_notebook, source_text};
use ruff_python_ast::Stmt;
use ty_module_resolver::{KnownModule, resolve_module_confident};
use ty_python_core::{FileScopeId, ProgramFile, SemanticIndex, semantic_index};
use ty_python_semantic::types::infer_complete_scope_types;

use crate::parallel::{self, ParallelIteratorExt};
use crate::{Db, Script, catch, should_check_semantics};

/// Share the initial indexing work among workers that are about to check classes.
/// The bundled `object` definition uses `typing_extensions.disjoint_base` and
/// checking that import consults `types.ModuleType`. Even a simple `-> None`
/// annotation needs `typing.final` on `types.NoneType`.
#[derive(Default)]
pub(super) struct ClassModules {
    next: AtomicUsize,
}

impl ClassModules {
    /// Start at most one shared index per file, alongside the other project checks.
    fn prefetch_next(&self, db: &dyn Db, file: ProgramFile<'_>) {
        const MODULES: [KnownModule; 4] = [
            KnownModule::Builtins,
            KnownModule::Types,
            KnownModule::Typing,
            KnownModule::TypingExtensions,
        ];

        if self.next.load(Ordering::Relaxed) >= MODULES.len()
            || is_notebook(db, file.file(db))
            || Script::for_file(db, file.file(db)).is_some()
        {
            return;
        }
        // A class with no methods may never need `typing`.
        let has_methods = parsed_module(db, file.python_file(db))
            .load(db)
            .suite()
            .iter()
            .filter_map(Stmt::as_class_def_stmt)
            .any(|class| class.body.iter().any(Stmt::is_function_def_stmt));
        if !has_methods {
            return;
        }

        let program = file.program(db);
        if let Some(module) = MODULES.get(self.next.fetch_add(1, Ordering::Relaxed))
            && let Some(stub) =
                resolve_module_confident(db, program.resolver_environment(db), &module.name())
                    .and_then(|module| module.file(db))
            && stub.path(db).is_vendored_path()
        {
            semantic_index(db, program.program_file(db, stub));
        }
    }
}

/// The minimum number of independent scopes within the top-level module needed
/// for a file to be eligible for prefetching.
const MIN_INNER_SCOPES: usize = 4;

pub(super) fn prefetch_scopes(
    db: &dyn Db,
    file: ProgramFile<'_>,
    class_modules: Option<&ClassModules>,
) -> Result<(), Diagnostic> {
    if rayon::current_num_threads() == 1 {
        return Ok(());
    }

    let source = file.file(db);
    let prefetch = || {
        if !should_check_semantics(db, source) || source_text(db, source).read_error().is_some() {
            return Ok(());
        }

        if let Some(modules) = class_modules {
            modules.prefetch_next(db, file);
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
