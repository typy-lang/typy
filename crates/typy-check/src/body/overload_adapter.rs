//! The adapters of overloads that calls unpacking with `*` or `**` go through (TYP-35): such
//! a call passes each value it unpacks as it is, so it binds to a function with the
//! overload's own parameter types, which converts each to the implementation's and calls it.

use typy_diagnostics::Span;

use super::Program;
use crate::check::overload_fit::OverloadView;
use crate::typed::{
    Argument, FunctionId, FunctionSignature, SignatureParameter, SymbolKind, TypedExpr,
    TypedExprKind, TypedFunction, TypedStmt,
};

impl Program {
    /// Returns the adapter of the overload `index` of `function`, whose parameters are the
    /// overload's, `view`, with the implementation's defaults, made the first time.
    pub(crate) fn overload_adapter(
        &mut self,
        (function, index): (FunctionId, usize),
        view: &OverloadView,
        span: Span,
    ) -> FunctionId {
        if let Some(made) = self.overload_adapters.get(&(function, index)) {
            return *made;
        }
        let implementation = self.signatures[function.0 as usize].clone();
        let parameters: Vec<SignatureParameter> = view
            .signature
            .parameters
            .iter()
            .zip(&view.positions)
            .map(|(parameter, at)| {
                let own = &implementation.parameters[*at];
                SignatureParameter {
                    default: own.default.clone(),
                    default_call: own.default_call.clone(),
                    ..parameter.clone()
                }
            })
            .collect();
        let symbols: Vec<_> = parameters
            .iter()
            .map(|parameter| {
                self.add_symbol(
                    &parameter.name,
                    SymbolKind::Parameter,
                    parameter.ty.clone(),
                    span,
                )
            })
            .collect();
        let arguments = symbols
            .iter()
            .zip(&parameters)
            .zip(&view.positions)
            .map(|((symbol, given), at)| {
                let read = TypedExpr {
                    kind: TypedExprKind::Local(*symbol),
                    ty: given.ty.clone(),
                    span,
                };
                Argument {
                    passed: crate::typed::Passed::Position,
                    parameter: *at,
                    value: super::BodyChecker::converted(
                        read,
                        Some(crate::check::overload_fit::held_type(
                            &implementation.parameters[*at],
                        )),
                    ),
                }
            })
            .collect();
        let call = TypedExpr {
            kind: TypedExprKind::Call {
                function,
                arguments,
                dispatch: true,
            },
            ty: implementation.returns.clone(),
            span,
        };
        let returns = view.signature.returns.clone();
        let signature = FunctionSignature {
            parameters,
            returns: returns.clone(),
        };
        let id = self.next_function();
        self.signatures.push(signature.clone());
        let name = format!("<overload {index} of fn{}>", function.0);
        self.functions.push(Some(TypedFunction {
            id,
            name: name.clone(),
            qualified_name: name,
            module: self.module.clone(),
            signature,
            parameters: symbols,
            locals: Vec::new(),
            body: vec![TypedStmt::Return {
                value: Some(super::BodyChecker::overload_result(call, &returns)),
                span,
            }],
            span,
            generic: false,
            named_targets: Vec::new(),
            generator: None,
        }));
        self.overload_adapters.insert((function, index), id);
        id
    }
}
