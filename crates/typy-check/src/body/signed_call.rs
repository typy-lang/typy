//! Checks a call through a function value whose type keeps its parameters' names, kinds and
//! defaults, and a call of a `Callable[P, R]` that passes on `*args: P.args` and
//! `**kwargs: P.kwargs` (GEN-06, ADR-0131).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use crate::callable_signature::CallableParameter;
use crate::generic::TypeParameterKind;
use crate::typed::{FunctionSignature, Passed, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns the call through `callee` when its type keeps its signature or is a
    /// `Callable[P, R]` called with `*args, **kwargs` of `P`; `callee` back for any other.
    pub(super) fn value_with_signature(
        &mut self,
        callee: TypedExpr,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Result<TypedExpr, TypedExpr> {
        if let Type::SignedCallable {
            parameters,
            returns,
        } = &callee.ty
        {
            let (parameters, returns) = (parameters.to_vec(), returns.as_ref().clone());
            return Ok(self.signed_call(
                callee,
                (&parameters, &returns),
                (arguments, keywords),
                span,
            ));
        }
        let Some((parameters, returns)) = callee
            .ty
            .callable_parts()
            .map(|(parameters, returns)| (parameters.to_vec(), returns.clone()))
        else {
            return Err(callee);
        };
        match self.specification_call(
            &callee,
            (&parameters, &returns),
            (arguments, keywords),
            span,
        ) {
            Some(call) => Ok(call),
            None => Err(callee),
        }
    }

    /// Returns the call through `callee`, of a type that keeps its signature: its arguments
    /// bound by position and by name as a call of the function by name binds them, each
    /// parameter no argument fills given its default, and every value passed in the order of
    /// the parameters.
    pub(super) fn signed_call(
        &mut self,
        callee: TypedExpr,
        (parameters, returns): (&[CallableParameter], &Type),
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> TypedExpr {
        let signature = FunctionSignature {
            parameters: parameters
                .iter()
                .map(CallableParameter::signature_parameter)
                .collect(),
            returns: returns.clone(),
        };
        let name = callee.ty.to_string();
        let bound = match self.bind_to(&signature, 0, &name, arguments, keywords, span) {
            Ok(bound) => bound,
            Err(failed) => return failed,
        };
        if bound.iter().any(|argument| {
            matches!(
                argument.passed,
                Passed::Items(_) | Passed::Tail | Passed::Entries
            )
        }) {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(201),
                    span,
                    "`*` and `**` in a call of a function value, which binds by the names of the \
                     function it holds, are planned for TyPy 1.0 (EXP-21)",
                )
                .with_rule(RuleId::EXP_21)
                .with_help("pass the values by position or by name"),
                span,
            );
        }
        let mut ordered = Vec::with_capacity(parameters.len());
        for (index, parameter) in parameters.iter().enumerate() {
            let given = bound
                .iter()
                .find(|argument| argument.parameter == index)
                .map(|argument| argument.value.clone());
            let value = given.unwrap_or_else(|| {
                let constant = parameter
                    .default
                    .as_ref()
                    .map_or(TypedConstant::None, |default| default.0.clone());
                let ty = constant_type(&constant);
                Self::converted(
                    Self::typed(TypedExprKind::Constant(constant), ty, span),
                    Some(&parameter.ty),
                )
            });
            ordered.push(value);
        }
        Self::typed(
            TypedExprKind::CallValue {
                callee: Box::new(callee),
                arguments: ordered,
            },
            returns.clone(),
            span,
        )
    }

    /// Returns the call of a `Callable[P, R]`, or of `Callable[Concatenate[A, P], R]`, that
    /// passes the arguments for the types before `P`, then `*args` and `**kwargs` of the same
    /// `P`, as PEP 612 lets a generic body call it; `None` for any other call.
    pub(super) fn specification_call(
        &mut self,
        callee: &TypedExpr,
        (parameters, returns): (&[Type], &Type),
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<TypedExpr> {
        let (Type::Parameter(spec), before) = parameters.split_last()? else {
            return None;
        };
        if spec.kind != TypeParameterKind::Parameters {
            return None;
        }
        let (Expr::Starred { value: args, .. }, given) = arguments.split_last()? else {
            return None;
        };
        let [
            Keyword {
                name: None,
                value: kwargs,
                ..
            },
        ] = keywords
        else {
            return None;
        };
        let holds_spec = |this: &mut Self, value: &Expr| matches!(this.peek_type(value), Some(Type::Parameter(found)) if found == *spec);
        if !holds_spec(self, args) || !holds_spec(self, kwargs) {
            return None;
        }
        if given.len() != before.len() {
            for argument in given {
                self.expression(argument);
            }
            let message = format!(
                "a value of type {} takes {} argument{} before `*args`, and {} {} given",
                callee.ty,
                before.len(),
                if before.len() == 1 { "" } else { "s" },
                given.len(),
                if given.len() == 1 { "is" } else { "are" },
            );
            return Some(
                self.error(
                    Diagnostic::new(DiagnosticCode::error(404), span, message)
                        .with_rule(RuleId::GEN_06),
                    span,
                ),
            );
        }
        let values = given
            .iter()
            .zip(before)
            .enumerate()
            .map(|(position, (argument, parameter))| {
                let value = self.expression_expecting(argument, Some(parameter));
                self.expected(value, parameter, &format!("argument {}", position + 1))
            })
            .collect();
        // A generic body is checked, never compiled; each copy spells `P` out (ADR-0131).
        Some(Self::typed(
            TypedExprKind::CallValue {
                callee: Box::new(callee.clone()),
                arguments: values,
            },
            returns.clone(),
            span,
        ))
    }

    /// Returns the arguments and keywords of a call in a copy that passes on `*args` and
    /// `**kwargs` of the `P` it spells out: those parameters in their place, each by position
    /// or by name as it is passed (GEN-06); `None` for any other call.
    pub(super) fn spread_arguments(
        &self,
        arguments: &[Expr],
        keywords: &[Keyword],
    ) -> Option<(Vec<Expr>, Vec<Keyword>)> {
        let Some(crate::callable_signature::Spread::Signature {
            args,
            kwargs,
            parameters,
        }) = self.spread.as_ref()
        else {
            return None;
        };
        let (Expr::Starred { value, span }, given) = arguments.split_last()? else {
            return None;
        };
        let [
            Keyword {
                name: None,
                value: double,
                ..
            },
        ] = keywords
        else {
            return None;
        };
        if !matches!(value.as_ref(), Expr::Name { id, .. } if id == args)
            || !matches!(double, Expr::Name { id, .. } if id == kwargs)
        {
            return None;
        }
        let span = *span;
        let name = |id: &str| Expr::Name {
            id: id.to_owned(),
            span,
        };
        let mut positional = given.to_vec();
        let mut named = Vec::new();
        for parameter in parameters {
            match parameter.kind {
                typy_source::syntax::ParameterKind::PositionalOnly
                | typy_source::syntax::ParameterKind::Normal => {
                    positional.push(name(&parameter.name));
                }
                typy_source::syntax::ParameterKind::VarPositional => {
                    positional.push(Expr::Starred {
                        value: Box::new(name(&parameter.name)),
                        span,
                    });
                }
                typy_source::syntax::ParameterKind::KeywordOnly => named.push(Keyword {
                    name: Some(typy_source::syntax::Identifier {
                        name: parameter.name.clone(),
                        span,
                    }),
                    value: name(&parameter.name),
                    span,
                }),
                typy_source::syntax::ParameterKind::VarKeyword => named.push(Keyword {
                    name: None,
                    value: name(&parameter.name),
                    span,
                }),
            }
        }
        Some((positional, named))
    }
}

/// Returns the type of a constant default.
fn constant_type(constant: &TypedConstant) -> Type {
    match constant {
        TypedConstant::None => Type::NoneType,
        TypedConstant::Bool(_) => Type::Bool,
        TypedConstant::Int(_) => Type::Int,
        TypedConstant::Float(_) => Type::Float,
        TypedConstant::Str(_) | TypedConstant::StrPoints(_) => Type::Str,
        TypedConstant::Bytes(_) => Type::Bytes,
    }
}
