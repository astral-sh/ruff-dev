//! Identify built-in collections without inferring their elements.

use ruff_db::parsed::parsed_module;
use ruff_python_ast as ast;
use smallvec::SmallVec;
use ty_python_core::narrowing_constraints::ScopedNarrowingConstraint;
use ty_python_core::{
    BindingKind, Statement, definition::Definition, expression::Expression, semantic_index,
};

use crate::types::{KnownClass, Signature, Type, signatures::CallableSignature};
use crate::{Db, ProgramEnvironment, SemanticModel};

/// Look up the method on every possible receiver class without specializing it.
/// Only properties shared by all overloads on all receivers are reliable.
pub(crate) fn unspecialized_method_signatures<'db>(
    db: &'db dyn Db,
    env: &ProgramEnvironment<'db>,
    callable: Expression<'db>,
) -> Option<impl Iterator<Item = &'db Signature<'db>>> {
    let scope = callable.scope(db).file_scope_id(db);
    if !scope.is_global() {
        return None;
    }

    let module = parsed_module(db, callable.python_file(db)).load(db);
    let attribute = callable.node_ref(db).node(&module).as_attribute_expr()?;
    let subscript = attribute.value.as_subscript_expr()?;
    let name = subscript.value.as_name_expr()?;
    let index = semantic_index(db, callable.program_file(db));

    // A tracked subscript can have its own binding or narrowing constraint.
    if index.try_expression_use_id(subscript.into()).is_some() {
        return None;
    }

    // Earlier calls can make this statement unreachable, but on paths that
    // reach it the sole unnarrowed binding still determines the receiver.
    let binding = index
        .use_def_map(db, scope)
        .bindings_at_use(index.try_expression_use_id(name.into())?)
        .as_single()?;
    if binding.kind != BindingKind::Default
        || binding.narrowing_constraint.constraint() != ScopedNarrowingConstraint::ALWAYS_TRUE
    {
        return None;
    }
    let definition = binding.binding.definition()?;
    let assignment = definition.kind(db).as_unannotated_assignment()?;
    // Avoid creating a cache entry for unrelated assignments.
    match assignment.value(&module) {
        ast::Expr::Dict(_) | ast::Expr::List(_) => {}
        ast::Expr::Call(call) if call.func.as_name_expr()?.id == "dict" => {}
        _ => return None,
    }
    let classes = subscript_classes(db, CollectionBinding::new(db, definition)).as_ref()?;
    let mut signatures = SmallVec::<[&CallableSignature<'db>; 3]>::new();
    for class in classes {
        let class = class.try_to_class_literal(db, env)?;
        // Custom stubs can change subscripting and method binding.
        if !class.file(db).path(db).is_vendored_path() {
            return None;
        }
        let receiver = Type::instance(db, env, class.identity_specialization(db));
        let Type::BoundMethod(method) = receiver
            .member(db, env, &attribute.attr)
            .place
            .ignore_possibly_undefined()?
        else {
            return None;
        };
        signatures.push(method.unbound_signatures(db)?);
    }
    Some(
        signatures
            .into_iter()
            .flat_map(|signature| signature.iter()),
    )
}

/// A separate key lets calls share the scan of a collection without reserving
/// a Salsa memo slot on every definition.
#[salsa::interned(heap_size=ruff_memory_usage::heap_size)]
struct CollectionBinding<'db> {
    #[returns(copy)]
    definition: Definition<'db>,
}

/// Find the possible result classes of subscripting an unannotated collection.
/// Any unknown source of elements, including unpacking, requires full inference.
#[salsa::tracked(returns(ref), cycle_result = |_, _, _| None, heap_size = ruff_memory_usage::heap_size)]
fn subscript_classes<'db>(
    db: &'db dyn Db,
    binding: CollectionBinding<'db>,
) -> Option<SmallVec<[KnownClass; 3]>> {
    let definition = binding.definition(db);
    let assignment = definition.kind(db).as_unannotated_assignment()?;
    let file = definition.program_file(db);
    let index = semantic_index(db, file);
    let scope = definition.file_scope(db);
    // An imported `Final` can supply the collection's type after an invalid
    // reassignment even though the import does not declare the name locally.
    if assignment.unpack().is_some()
        || index
            .place_table(scope)
            .place(definition.place(db))
            .is_declared()
        || index
            .use_def_map(db, scope)
            .declaration_sources_at_binding(definition)
            .is_some_and(|sources| sources.imported_final_candidates().next().is_some())
    {
        return None;
    }

    let module = parsed_module(db, index.python_file).load(db);
    let model = SemanticModel::new(db, file);
    let has_project_builtins = crate::place::project_builtins_scope(db, file.program(db)).is_some();
    let value_class = |value: &ast::Expr| {
        let Some(call) = value.as_call_expr() else {
            return collection_literal_class(value);
        };
        // A constructor re-exported from `__builtins__.pyi` can depend on this
        // very call being reachable. Let normal inference resolve that cycle.
        let name = call.func.as_name_expr()?;
        let class = collection_constructor_class(name)?;
        if has_project_builtins {
            return None;
        }
        model
            .definitely_has_builtin_binding(&name.id, name.into())
            .then_some(class)
    };

    let mut classes = SmallVec::new();
    let mut record = |value: &ast::Expr| {
        let class = value_class(value)?;
        if !classes.contains(&class) {
            classes.push(class);
        }
        Some(())
    };
    let mut uses = index.constraining_collection_uses(definition);
    let initializer = assignment.value(&module);
    match initializer {
        ast::Expr::Dict(dict) => {
            for item in &dict.items {
                item.key.as_ref()?;
                record(&item.value)?;
            }
        }
        ast::Expr::Call(call)
            if call.arguments.args.is_empty()
                && value_class(initializer) == Some(KnownClass::Dict) =>
        {
            for keyword in &call.arguments.keywords {
                keyword.arg.as_ref()?;
                record(&keyword.value)?;
            }
        }
        ast::Expr::List(list) => {
            // A slice assignment can contribute multiple elements.
            if uses.next().is_some() || list.elts.is_empty() {
                return None;
            }
            for element in &list.elts {
                record(element)?;
            }
            // The index could be a slice, in which case the result is a list.
            if !classes.contains(&KnownClass::List) {
                classes.push(KnownClass::List);
            }
            return Some(classes);
        }
        _ => return None,
    }

    for (statement, _) in uses {
        let Statement::Other(statement) = statement else {
            return None;
        };
        if statement.file_scope(db) != scope {
            return None;
        }
        let assignment = statement.node_ref(db).node(&module).as_assign_stmt()?;
        record(&assignment.value)?;
    }
    (!classes.is_empty()).then_some(classes)
}

pub(super) fn collection_literal_class(expr: &ast::Expr) -> Option<KnownClass> {
    match expr {
        ast::Expr::Dict(_) => Some(KnownClass::Dict),
        ast::Expr::List(_) => Some(KnownClass::List),
        ast::Expr::Set(_) => Some(KnownClass::Set),
        _ => None,
    }
}

/// Recognize the spelling of a collection constructor. Callers must also check its binding.
pub(super) fn collection_constructor_class(name: &ast::ExprName) -> Option<KnownClass> {
    match name.id.as_str() {
        "dict" => Some(KnownClass::Dict),
        "list" => Some(KnownClass::List),
        "set" => Some(KnownClass::Set),
        _ => None,
    }
}
