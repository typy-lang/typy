//! Hidden functions the checker writes as Python syntax and checks as the program's own, in a
//! module that binds no name, so their bodies read the built-ins whatever the program binds
//! (TYP-25).

use typy_diagnostics::{Diagnostics, Span};
use typy_source::syntax::{ParameterKind, Stmt};

use super::BodyChecker;
use super::hidden_syntax::Write;
use crate::check::Definition;
use crate::typed::{FunctionId, FunctionSignature, SignatureParameter};
use crate::types::Type;

/// What a hidden function is called and what it takes.
pub(super) struct HiddenFunction<'name> {
    /// Its `__name__` and `__qualname__`.
    pub(super) name: &'name str,
    /// Its parameters.
    pub(super) parameters: Vec<SignatureParameter>,
    /// Its result type.
    pub(super) returns: Type,
}

/// Returns a parameter `name` of type `ty` given only by position.
pub(super) fn positional(name: &str, ty: Type) -> SignatureParameter {
    SignatureParameter {
        name: name.to_owned(),
        ty,
        default: None,
        default_call: None,
        kind: ParameterKind::PositionalOnly,
    }
}

impl BodyChecker<'_> {
    /// Checks `statements` as the body of a new hidden function and returns it, or the errors
    /// of its body. A body with errors is replaced by one that raises `TypeError`, so the
    /// function the program holds always runs.
    pub(super) fn hidden_function(
        &mut self,
        hidden: HiddenFunction<'_>,
        statements: &[Stmt],
        span: Span,
    ) -> Result<FunctionId, Diagnostics> {
        let function = self.program.next_function();
        self.program.signatures.push(FunctionSignature {
            parameters: Vec::new(),
            returns: Type::Error,
        });
        self.program.functions.push(None);
        self.hidden_function_at(function, hidden, statements, span)
    }

    /// Checks `statements` as the body of the hidden function `function`, whose number the
    /// program holds already, and returns it, as `hidden_function` does.
    pub(super) fn hidden_function_at(
        &mut self,
        function: FunctionId,
        hidden: HiddenFunction<'_>,
        statements: &[Stmt],
        span: Span,
    ) -> Result<FunctionId, Diagnostics> {
        let signature = FunctionSignature {
            parameters: hidden.parameters,
            returns: hidden.returns,
        };
        self.program.signatures[function.0 as usize] = signature.clone();
        let parameters: Vec<(String, Span)> = signature
            .parameters
            .iter()
            .map(|parameter| (parameter.name.clone(), span))
            .collect();
        let definition = |body| Definition {
            name: hidden.name.to_owned(),
            qualified_name: hidden.name.to_owned(),
            class: None,
            takes_instance: false,
            copy_of: None,
            home: None,
            signature: signature.clone(),
            type_parameters: Vec::new(),
            type_arguments: Vec::new(),
            parameters: parameters.clone(),
            body,
            span,
        };
        let neutral = self.program.neutral_context();
        let current = self.program.swap_module_context(neutral);
        let mut found = Diagnostics::new();
        Self::check_body_of(
            self.program,
            function,
            &definition(statements),
            None,
            &mut found,
        );
        if !found.is_empty() {
            let write = Write { span };
            let refused = [write
                .raise_type_error(write.text(&format!("{}() does not run in TyPy", hidden.name)))];
            let mut ignored = Diagnostics::new();
            Self::check_body_of(
                self.program,
                function,
                &definition(&refused),
                None,
                &mut ignored,
            );
        }
        self.program.swap_module_context(current);
        if found.is_empty() {
            Ok(function)
        } else {
            Err(found)
        }
    }

    /// Returns `<as N>(value)`, the value converted to `target` where a hidden body reads it.
    pub(super) fn written_as(
        &mut self,
        write: Write,
        value: typy_source::syntax::Expr,
        target: &Type,
    ) -> typy_source::syntax::Expr {
        let number = self.program.hidden_targets.len();
        self.program.hidden_targets.push(target.clone());
        write.call_name(&format!("<as {number}>"), vec![value])
    }
}
