use std::panic::AssertUnwindSafe;

use rayon::iter::ParallelIterator;
use ruff_db::diagnostic::Diagnostic;
use ruff_db::parsed::{ParsedModuleRef, parsed_module};
use ty_python_core::{FileScopeId, ProgramFile, SemanticIndex};

use crate::parallel::{self, ParallelIteratorExt};
use crate::{Db, catch};

use super::{prefetch_root, sorted_children};

pub(super) fn prefetch_module(
    db: &dyn Db,
    file: ProgramFile<'_>,
    index: &SemanticIndex<'_>,
) -> Result<(), Diagnostic> {
    let source = file.file(db);
    let root = FileScopeId::global();
    let mut children = sorted_children(index, root);

    // With one file to check, other workers would be idle during module inference.
    // Give each one a function whose signature and body don't use module bindings.
    let parsed = parsed_module(db, file.python_file(db)).load(db);
    let functions: Vec<_> = children
        .extract_if(.., |(_, child)| {
            can_infer_with_module(&parsed, index, *child)
        })
        .take(rayon::current_num_threads() - 1)
        .collect();
    if functions.is_empty() {
        return prefetch_root(db, source, index, root, Some(children));
    }

    // Only the module has children to schedule. They can start as soon as the
    // module finishes, even if one of the independent functions is still running.
    let module = rayon::iter::once((root, Some(children)));
    let functions = parallel::schedule_in_order(functions).map(|(_, id)| (id, None));
    module
        .chain(functions)
        .map_with_db(db, |db, (id, children)| {
            let prefetch = || prefetch_root(db, source, index, id, children);
            catch(db, source, AssertUnwindSafe(prefetch))?
        })
        .collect()
}

/// Keep functions whose signature or body might depend on the module on the
/// usual parent-first path. Nested scopes can introduce further dependencies.
fn can_infer_with_module(
    module: &ParsedModuleRef,
    index: &SemanticIndex<'_>,
    id: FileScopeId,
) -> bool {
    let Some(function) = index.scope(id).node().as_function() else {
        return false;
    };
    let function = function.node(module);
    if !function.decorator_list.is_empty()
        || function.type_params.is_some()
        || function.returns.is_some()
        || function.parameters.iter().any(|parameter| {
            parameter.annotation().is_some()
                || parameter
                    .default()
                    .is_some_and(|default| !default.is_literal_expr())
        })
        || index.child_scopes(id).next().is_some()
    {
        return false;
    }

    // Free names such as `len` are fine unless the module shadows them.
    let globals = index.place_table(FileScopeId::global());
    index.place_table(id).symbols().all(|symbol| {
        symbol.is_local()
            || (!symbol.is_global()
                && !symbol.is_nonlocal()
                && globals
                    .symbol_by_name(symbol.name())
                    .is_none_or(|global| !global.is_bound() && !global.is_declared()))
    })
}

#[cfg(test)]
mod tests {
    use ruff_db::files::system_path_to_file;
    use ruff_db::parsed::parsed_module;
    use ruff_db::system::{DbWithWritableSystem as _, SystemPathBuf};
    use ty_python_core::{FileScopeId, semantic_index};
    use ty_python_semantic::Db as _;

    use crate::ProjectMetadata;
    use crate::db::testing::TestDb;

    use super::can_infer_with_module;

    #[test]
    fn selects_functions_without_module_bindings() -> anyhow::Result<()> {
        let mut db = TestDb::new(ProjectMetadata::new("test", SystemPathBuf::from("/")));
        let path = "/module.py";
        db.write_file(
            path,
            r#"
value = 42
declared: int
def local(value=None): return value
def builtin(items): return len(items)
def reads_global(): return value
def reads_declaration(): return declared
def recursive(): return recursive()
def writes_global():
    global new
    new = 0
def nested(): return lambda: value
def default(x=value): return x
def annotated(x: int): return x
def annotated_return() -> int: return 1
def generic[T](x): return x
@lambda _: lambda: decorated
def decorated(x): return x
class Example:
    def method(self): return self
"#,
        )?;
        let file = db.program_file(system_path_to_file(&db, path)?);
        let module = parsed_module(&db, file.python_file(&db)).load(&db);
        let index = semantic_index(&db, file);
        let functions: Vec<_> = index
            .independent_child_scopes(FileScopeId::global())
            .filter(|id| can_infer_with_module(&module, index, *id))
            .map(|id| {
                let function = index.scope(id).node().as_function().unwrap();
                function.node(&module).name.as_str()
            })
            .collect();
        assert_eq!(functions, ["local", "builtin"]);
        Ok(())
    }
}
