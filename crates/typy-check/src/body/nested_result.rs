//! The result of a nested function without a result annotation: the types its `return`
//! statements give, found by looking at its body where its `def` runs, with the names it
//! captures as the function around it holds them there (TYP-33, ADR-0109). A generator, a
//! function that names itself, one with type parameters of its own and one that reads a name
//! with no type yet keep the annotation, E0204.

use typy_diagnostics::Diagnostics;
use typy_source::syntax::{Expr, Stmt};

use super::BodyChecker;
use super::nested_function::Closure;
use crate::check::{Definition, FunctionParts, missing_result};
use crate::typed::FunctionId;
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns the result of the nested function `function`, defined by `parts` as `found`
    /// with `closure`, which has no result annotation; reports the reason one is needed, or
    /// the errors its body holds.
    pub(super) fn nested_result(
        &mut self,
        (parts, found): (&FunctionParts<'_>, &Definition<'_>),
        function: FunctionId,
        closure: &Closure,
    ) -> Type {
        let name = &parts.name.name;
        let reason = if parts.body.iter().any(super::has_yield) {
            Some((
                "a generator's type depends on what it yields and is sent",
                "write its type, such as `-> Generator[int, None, None]`",
            ))
        } else if names_itself(parts.body, name) {
            Some((
                "it calls or names itself",
                "write its result type, such as `-> int`",
            ))
        } else if !found.type_parameters.is_empty() {
            Some((
                "it has type parameters of its own",
                "write its result type, such as `-> T`",
            ))
        } else {
            None
        };
        if let Some(reason) = reason {
            return missing_result(name, parts.name.span, Some(reason), self.diagnostics);
        }
        let (result, errors) = self.look_at_nested(function, found, closure);
        // The check of the body that follows finds the same errors, which are kept once.
        if errors.has_errors() {
            self.diagnostics.extend(errors);
            return result;
        }
        // A name with no type yet reads as the error type, which reports nothing itself.
        if result.has_error() {
            let reason = (
                "its body reads a name with no type yet where it is defined, such as a variable \
                 assigned after it",
                "write its result type, such as `-> int`",
            );
            return missing_result(name, parts.name.span, Some(reason), self.diagnostics);
        }
        result
    }

    /// Returns the union of the types the body of `found` returns, after looking at it with its
    /// effects undone, and the diagnostics the look found.
    fn look_at_nested(
        &mut self,
        function: FunctionId,
        found: &Definition<'_>,
        closure: &Closure,
    ) -> (Type, Diagnostics) {
        let program = &mut *self.program;
        let snapshot = program.snapshot(program.module_first_class());
        let outer = program.inferring.replace((function, Vec::new()));
        program.closures.insert(function, closure.variables());
        let mut found_errors = Diagnostics::new();
        Self::check_body_of(
            program,
            function,
            found,
            Some(closure.clone()),
            &mut found_errors,
        );
        let returned = program
            .inferring
            .take()
            .map(|(_, types)| types)
            .unwrap_or_default();
        program.inferring = outer;
        program.undo(snapshot);
        program.forget_function(function);
        program.cells.remove(&function);
        (Type::union(returned), found_errors)
    }
}

/// Returns true when a body, outside the functions it defines, reads `name`, as a function
/// that calls itself does.
fn names_itself(body: &[Stmt], name: &str) -> bool {
    let mut found = false;
    for statement in body {
        crate::check::visit_statement(statement, &mut |expression| {
            found |= matches!(expression, Expr::Name { id, .. } if id == name);
        });
    }
    found
}
