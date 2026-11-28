//! Calls of a method whose signature names `typing.Self` (TYP-30, ADR-0113): `Self` is the
//! type of the instance the call is made through, so a call through an instance of a derived
//! class takes and gives instances of that class. The method runs as its own class's, given
//! each argument as its parameter holds it, and its result is read as the derived class's
//! after a test of its class.

use typy_diagnostics::Span;
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use crate::typed::{
    Argument, FunctionId, FunctionSignature, SignatureParameter, TypedExpr, TypedExprKind,
};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns the call of the method `target` through an instance of type `receiver`, the
    /// instance argument in `bound`, read through its overloads or its `Self` type; `None`
    /// when it has neither.
    pub(super) fn method_call_by_signature(
        &mut self,
        (target, signature): (FunctionId, &FunctionSignature),
        (receiver, bound): (&Type, Vec<Argument>),
        name: &str,
        given: (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<TypedExpr> {
        if let Some(call) =
            self.overloaded_method_call((target, signature), bound.clone(), name, given, span)
        {
            return Some(call);
        }
        if let Some(call) =
            self.protocol_overloaded_call((target, signature), bound.clone(), name, given, span)
        {
            return Some(call);
        }
        self.call_reading_self(
            (target, signature),
            (receiver, bound),
            true,
            name,
            given,
            span,
        )
    }

    /// Returns the call of `target`, whose signature names `Self`, with `Self` read as
    /// `receiver`, the type of the instance or the class the call is made through, after the
    /// arguments already in `bound`; `None` when the signature does not name it. A method
    /// call is dispatched through its class's table when `dispatch` says so.
    pub(super) fn call_reading_self(
        &mut self,
        (target, signature): (FunctionId, &FunctionSignature),
        (receiver, bound): (&Type, Vec<Argument>),
        dispatch: bool,
        name: &str,
        given: (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<TypedExpr> {
        let names_self = signature.returns.has_self()
            || signature
                .parameters
                .iter()
                .any(|parameter| parameter.ty.has_self());
        if !names_self {
            return None;
        }
        let read = FunctionSignature {
            parameters: signature
                .parameters
                .iter()
                .map(|parameter| SignatureParameter {
                    ty: parameter.ty.with_self(Some(receiver)),
                    ..parameter.clone()
                })
                .collect(),
            returns: signature.returns.read_through(receiver),
        };
        let mut bound = bound;
        match self.bind_read((signature, &read), bound.len(), name, given, span) {
            Ok(arguments) => bound.extend(arguments),
            Err(error) => return Some(error),
        }
        let call = Self::typed(
            TypedExprKind::Call {
                function: target,
                arguments: bound,
                dispatch,
            },
            signature.returns.value_type(),
            span,
        );
        let wanted = read.returns.value_type();
        if call.ty == wanted || call.ty.has_error() {
            return Some(call);
        }
        let kept = call.clone();
        Some(Self::tested_as(call, &wanted, span).unwrap_or(kept))
    }
}

impl BodyChecker<'_> {
    /// Returns the arguments of a call bound to `read`, the signature `signature` with `Self`
    /// read as what the call is made through, after the first `skip` parameters; each value is
    /// converted to the type its parameter holds when the function runs.
    fn bind_read(
        &mut self,
        (signature, read): (&FunctionSignature, &FunctionSignature),
        skip: usize,
        name: &str,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Result<Vec<Argument>, TypedExpr> {
        let arguments = self.bind_to(read, skip, name, arguments, keywords, span)?;
        Ok(arguments
            .into_iter()
            .map(|argument| {
                let held = signature.parameters[argument.parameter].ty.value_type();
                let held = match held {
                    Type::TupleOf(item) if argument.passed == crate::typed::Passed::Position => {
                        *item
                    }
                    other => other,
                };
                Argument {
                    value: Self::converted(argument.value, Some(&held)),
                    ..argument
                }
            })
            .collect())
    }

    /// Returns the arguments of a call of `init`, the `__init__` of the class whose instances
    /// are `made`, with `Self` in its parameters read as that class (TYP-36); `None` when no
    /// parameter names `Self`.
    pub(super) fn init_arguments(
        &mut self,
        (init, made): (FunctionId, &Type),
        name: &str,
        given: (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<Result<Vec<Argument>, TypedExpr>> {
        let signature = self.program.signatures[init.0 as usize].clone();
        if !signature
            .parameters
            .iter()
            .any(|parameter| parameter.ty.has_self())
        {
            return None;
        }
        let read = FunctionSignature {
            parameters: signature
                .parameters
                .iter()
                .map(|parameter| SignatureParameter {
                    ty: parameter.ty.with_self(Some(made)),
                    ..parameter.clone()
                })
                .collect(),
            returns: signature.returns.clone(),
        };
        Some(self.bind_read((&signature, &read), 1, name, given, span))
    }
}

/// Returns a signature whose parameters name `Self` with `Self` read as the method's own
/// class, for a call not made through an instance; `None` when no parameter names it.
pub(super) fn through_own_class(signature: &FunctionSignature) -> Option<FunctionSignature> {
    if !signature
        .parameters
        .iter()
        .any(|parameter| parameter.ty.has_self())
    {
        return None;
    }
    Some(FunctionSignature {
        parameters: signature
            .parameters
            .iter()
            .map(|parameter| SignatureParameter {
                ty: parameter.ty.with_self(None),
                ..parameter.clone()
            })
            .collect(),
        returns: signature.returns.clone(),
    })
}
