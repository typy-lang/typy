//! Reads a function of the program as a value, and checks a call through a function value
//! (FUN-05, ADR-0060).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Identifier, Keyword, ParameterKind};

use super::BodyChecker;
use crate::typed::{ClassId, FunctionId, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns the function object of `function`, named `name`, of the `Callable` type of its
    /// parameters and its result. A generic function has a copy for each set of types and no
    /// one function object, and a `Callable` passes every argument by position, so a
    /// function with a keyword-only parameter has no `Callable` type; both are E0202.
    pub(super) fn function_value(
        &mut self,
        function: FunctionId,
        name: &str,
        span: Span,
    ) -> TypedExpr {
        if let Some(refused) = self.refused_placed_value(function, name, span) {
            return refused;
        }
        if self.program.generic(function).is_some() {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(202),
                    span,
                    format!(
                        "the generic function `{name}` is a copy for each set of types, so it \
                         has no one value"
                    ),
                )
                .with_rule(RuleId::FUN_05)
                .with_help(format!(
                    "define a function of the types you need that calls `{name}`"
                )),
                span,
            );
        }
        let signature = &self.program.signatures[function.0 as usize];
        // Where its signature is wanted, the value keeps its parameters' names, kinds and
        // defaults (GEN-06).
        if self.value_context == super::ValueContext::Signed
            && !signature
                .parameters
                .iter()
                .any(|parameter| parameter.kind.is_variadic())
        {
            let ty = super::nested_function::signed_callable(signature);
            self.program.valued.insert(function);
            return Self::typed(TypedExprKind::FunctionValue(function), ty, span);
        }
        let ty = Type::Callable {
            parameters: signature
                .parameters
                .iter()
                .map(|parameter| parameter.ty.clone())
                .collect(),
            returns: Box::new(signature.returns.clone()),
        };
        // Held as `Any` or `object`, the value needs no `Callable` spelling: a call through it
        // binds as a call by name does (ADR-0128).
        if self.value_context == super::ValueContext::Open {
            self.program.valued.insert(function);
            return Self::typed(TypedExprKind::FunctionValue(function), ty, span);
        }
        if let Some(refused) = self.refused_variadic_value(function, name, span) {
            return refused;
        }
        let signature = &self.program.signatures[function.0 as usize];
        if let Some(parameter) = signature
            .parameters
            .iter()
            .find(|parameter| parameter.kind == ParameterKind::KeywordOnly)
        {
            let message = format!(
                "`{name}` takes `{}` by keyword only, and a `Callable` passes every argument \
                 by position, so `{name}` has no `Callable` type",
                parameter.name
            );
            return self.error(
                Diagnostic::new(DiagnosticCode::error(202), span, message)
                    .with_rule(RuleId::FUN_05),
                span,
            );
        }
        self.program.valued.insert(function);
        Self::typed(TypedExprKind::FunctionValue(function), ty, span)
    }

    /// Returns E0203 when `function`, named `name`, has a `*args` or `**kwargs` parameter and
    /// is read where no `Callable` is expected: its own type has no `Callable` spelling, so it
    /// takes the one its context expects (FUN-19, ADR-0080).
    pub(super) fn refused_variadic_value(
        &mut self,
        function: FunctionId,
        name: &str,
        span: Span,
    ) -> Option<TypedExpr> {
        // `*args: P.args, **kwargs: P.kwargs` make the value a `Callable[P, R]`; only `P`
        // makes the type of a variadic parameter a type parameter (GEN-06).
        let parameter = self.program.signatures[function.0 as usize]
            .parameters
            .iter()
            .find(|parameter| {
                parameter.kind.is_variadic() && !matches!(&parameter.ty, Type::Parameter(_))
            })?;
        let stars = if parameter.kind == ParameterKind::VarPositional {
            "*"
        } else {
            "**"
        };
        let message = format!(
            "`{name}` takes `{stars}{}`, so as a value it needs the `Callable` type its context \
             expects",
            parameter.name
        );
        let diagnostic = Diagnostic::new(DiagnosticCode::error(203), span, message)
            .with_rule(RuleId::FUN_19)
            .with_help(
                "annotate the variable with the types you call it with, such as \
                 `Callable[[int, int], int]`",
            );
        Some(self.error(diagnostic, span))
    }

    /// Returns the call of the value the attribute at `index` of `receiver`'s class holds,
    /// as in `self.on_done(result)`: a call through it when it is a function value (FUN-05),
    /// E0401 for any other value. The receiver was read as a value, so an instance whose
    /// `__init__` has not assigned every attribute yet was already refused (CLS-01).
    pub(super) fn attribute_call(
        &mut self,
        receiver: TypedExpr,
        (class, index): (ClassId, usize),
        name: &Identifier,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let Some(ty) = self.program.attribute_ty(class, index) else {
            for argument in arguments {
                self.expression(argument);
            }
            return self.type_not_known_yet(class, name, span);
        };
        if let Type::Callable { .. } | Type::SignedCallable { .. } = ty {
            let callee = Self::typed(
                TypedExprKind::Attribute {
                    object: Box::new(receiver),
                    index,
                },
                ty,
                name.span,
            );
            return self.call_value(callee, arguments, keywords, span);
        }
        for argument in arguments {
            self.expression(argument);
        }
        if ty.has_error() {
            return Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            );
        }
        let info = &self.program.classes[class.0 as usize];
        let message = format!(
            "`{}.{}` is {} and cannot be called",
            info.name,
            name.name,
            ty.with_article()
        );
        self.error(
            Diagnostic::new(DiagnosticCode::error(401), name.span, message)
                .with_rule(RuleId::EXP_02),
            span,
        )
    }

    /// Returns the call through `callee`, a function value: one argument by position for each
    /// parameter of its `Callable` type, each checked and converted as an argument of a call
    /// by name is. A `Callable` names no parameters, so a keyword argument is E0404.
    pub(super) fn call_value(
        &mut self,
        callee: TypedExpr,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        // A value that keeps its signature, and one of `Callable[P, R]`, bind otherwise
        // (GEN-06).
        let callee = match self.value_with_signature(callee, (arguments, keywords), span) {
            Ok(call) => return call,
            Err(callee) => callee,
        };
        // Each caller calls only a value of a `Callable` type.
        let (parameters, returns) = callee.ty.callable_parts().map_or_else(
            || (Vec::new(), Type::Error),
            |(parameters, returns)| (parameters.to_vec(), returns.clone()),
        );
        if let Some(keyword) = keywords.first() {
            // `**kwargs: P.kwargs` passed on is no value to check here (GEN-06).
            let passed_on = |each: &&Keyword| {
                each.name.is_none()
                    && matches!(&each.value, Expr::Name { id, .. }
                        if self.names_specification_part(id))
            };
            let values: Vec<&Expr> = arguments
                .iter()
                .chain(
                    keywords
                        .iter()
                        .filter(|each| !passed_on(each))
                        .map(|each| &each.value),
                )
                .collect();
            for argument in values {
                self.expression(argument);
            }
            // `**` binds by the names of the function the value holds, which its `Callable`
            // type does not carry (ADR-0083).
            if keyword.name.is_none() {
                self.unpacking_calls.push(span);
                return self.error(
                    Diagnostic::new(
                        DiagnosticCode::error(201),
                        keyword.span,
                        "`**` in a call of a function value, which binds by the names of the \
                         function it holds, is planned for TyPy 1.0 (EXP-21)",
                    )
                    .with_rule(RuleId::EXP_21)
                    .with_help("pass the values by position"),
                    span,
                );
            }
            let written = keyword
                .name
                .as_ref()
                .map_or_else(|| "**".to_owned(), |name| format!("{}=", name.name));
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    keyword.span,
                    format!(
                        "a value of type {} names no parameters, so `{written}` cannot be \
                         passed",
                        callee.ty
                    ),
                )
                .with_rule(RuleId::FUN_05)
                .with_help("pass the argument by position"),
                span,
            );
        }
        // `*` binds when the program runs, against the `Callable`'s parameters (EXP-22).
        if arguments
            .iter()
            .any(|argument| matches!(argument, typy_source::syntax::Expr::Starred { .. }))
        {
            return self.call_value_unpacked(callee, (parameters, returns), arguments, span);
        }
        if arguments.len() != parameters.len() {
            for argument in arguments {
                self.expression(argument);
            }
            let message = format!(
                "a value of type {} takes {} argument{}, and {} {} given",
                callee.ty,
                parameters.len(),
                if parameters.len() == 1 { "" } else { "s" },
                arguments.len(),
                if arguments.len() == 1 { "is" } else { "are" },
            );
            return self.error(
                Diagnostic::new(DiagnosticCode::error(404), span, message)
                    .with_rule(RuleId::FUN_05),
                span,
            );
        }
        let arguments = arguments
            .iter()
            .zip(&parameters)
            .enumerate()
            .map(|(position, (argument, parameter))| {
                let value = self.expression_expecting(argument, Some(parameter));
                self.expected(value, parameter, &format!("argument {}", position + 1))
            })
            .collect();
        Self::typed(
            TypedExprKind::CallValue {
                callee: Box::new(callee),
                arguments,
            },
            returns,
            span,
        )
    }
}
