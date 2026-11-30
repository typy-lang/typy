//! Instances of classes derived from `dict` or `list`, which are that built-in (CLS-48,
//! ADR-0143): where the class does not define what a program reads, they are read as the
//! built-in, the same object held as its built-in type.

use typy_diagnostics::Span;
use typy_source::syntax::{CompareOperator, Expr, Keyword};

use super::BodyChecker;
use crate::method::Method;
use crate::typed::{Argument, Passed, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns `value` as the built-in its class derives from, when it is an instance of
    /// such a class, and `value` itself otherwise.
    pub(super) fn built_in_view(value: TypedExpr) -> TypedExpr {
        // A `TypedDict` value is held as the `dict[str, Any]` it is read as where its keys do
        // not type it (TYP-32).
        if let Type::TypedDict(_) = value.ty {
            return TypedExpr {
                ty: Type::typed_dict_held(),
                ..value
            };
        }
        match built_in_of(&value.ty) {
            Some(built_in) => {
                let span = value.span;
                Self::typed(TypedExprKind::Upcast(Box::new(value)), built_in, span)
            }
            None => value,
        }
    }

    /// Returns the operands of a comparison with each instance of a class derived from `dict`
    /// or `list` as its built-in, but one whose class defines its own comparison, which the
    /// comparison calls; the container of `in` is always the built-in.
    pub(super) fn built_in_operands(
        operators: &[CompareOperator],
        operands: Vec<TypedExpr>,
    ) -> Vec<TypedExpr> {
        operands
            .into_iter()
            .enumerate()
            .map(|(position, operand)| {
                let container = position > 0
                    && matches!(
                        operators[position - 1],
                        CompareOperator::In | CompareOperator::NotIn
                    );
                let compares = matches!(&operand.ty, Type::Instance(class)
                    if class.operators.compares() || class.operators.orders());
                if container || !compares {
                    Self::built_in_view(operand)
                } else {
                    operand
                }
            })
            .collect()
    }

    /// Returns the contents a new instance of a class derived from `built_in` takes from the
    /// arguments of its built-in's constructor, as `dict(...)` or `list(...)` gives them, as
    /// the argument `update` or `extend` fills the instance with.
    pub(super) fn built_in_contents(
        &mut self,
        built_in: &Type,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Argument {
        let name = if matches!(built_in, Type::Dict(..)) {
            "dict"
        } else {
            "list"
        };
        let call = Expr::Call {
            function: Box::new(Expr::Name {
                id: name.to_owned(),
                span,
            }),
            arguments: arguments.to_vec(),
            keywords: keywords.to_vec(),
            span,
        };
        Argument {
            passed: Passed::Position,
            parameter: 0,
            value: self.expression_expecting(&call, Some(built_in)),
        }
    }

    /// Returns `instance.update(contents)` or `instance.extend(contents)` of an instance of a
    /// class derived from `dict` or `list`, which `super().__init__(...)` gives (CLS-48).
    pub(super) fn filled(instance: TypedExpr, contents: Argument, span: Span) -> TypedExpr {
        let receiver = Self::built_in_view(instance);
        let method = if matches!(receiver.ty, Type::Dict(..)) {
            Method::DictUpdate
        } else {
            Method::ListExtend
        };
        Self::typed(
            TypedExprKind::Method {
                receiver: Box::new(receiver),
                method,
                arguments: vec![contents],
            },
            Type::NoneType,
            span,
        )
    }

    /// Returns the receiver of a method `name` as its built-in, when it is an instance of a
    /// class derived from `dict` or `list` that does not define the method itself.
    pub(super) fn built_in_receiver(&self, receiver: TypedExpr, name: &str) -> TypedExpr {
        let defined = receiver
            .ty
            .class_id()
            .is_some_and(|class| self.program.method(class, name).is_some());
        if defined {
            return receiver;
        }
        Self::built_in_view(receiver)
    }
}

/// Returns the built-in type an instance of `ty` is, for a class derived from `dict` or
/// `list`.
pub(crate) fn built_in_of(ty: &Type) -> Option<Type> {
    match ty {
        Type::Instance(class) => class.builtin.as_deref().cloned(),
        _ => None,
    }
}
