//! Calls of a function whose result is `TypeGuard[T]` or `TypeIs[T]` (TYP-31, ADR-0114): the
//! call is the `isinstance` test of its first argument, a variable, against `T`, whose result
//! is the call's, so a test of it narrows the variable as `isinstance` does. The test runs
//! too, and a result it does not bear out raises `TypeError`, so a narrowed read never takes
//! a value of another type.

use super::BodyChecker;
use crate::guard_type::GuardKind;
use crate::typed::{AssignTarget, GuardCall, MemberTest, TypedExpr, TypedExprKind};
use crate::types::{Type, TypeObjectOf};

impl BodyChecker<'_> {
    /// Returns `call`, a call of the function `name`, as the guarded test of its argument for
    /// the parameter at `narrowed`, the first after a method's instance (TYP-37), when the
    /// function's result is a guard and that argument is a variable, and as it is otherwise.
    pub(super) fn guarded_call(
        &mut self,
        call: TypedExpr,
        (name, narrowed): (&str, usize),
        returns: &Type,
    ) -> TypedExpr {
        let Type::Guard(guard) = returns else {
            return call;
        };
        let TypedExprKind::Call { arguments, .. } = &call.kind else {
            return call;
        };
        let Some(argument) = arguments
            .iter()
            .find(|argument| argument.parameter == narrowed)
        else {
            return call;
        };
        // The argument is held as the parameter holds it, such as an `object`; the test reads
        // the variable itself.
        let mut value = &argument.value;
        while let TypedExprKind::Upcast(inner) | TypedExprKind::Wrap(inner) = &value.kind {
            value = inner;
        }
        if super::flow::narrowable_variable(value).is_none() {
            return call;
        }
        let value = value.clone();
        let classes: Vec<TypeObjectOf> = match &guard.target {
            Type::Optional(inner) => std::iter::once(TypeObjectOf::NoneType)
                .chain(inner.members().iter().filter_map(TypeObjectOf::of))
                .collect(),
            other => other
                .members()
                .iter()
                .filter_map(TypeObjectOf::of)
                .collect(),
        };
        let span = call.span;
        // An `object` or `Any` value is a container of `T` when it holds its items as `T`
        // declares them; where the call is true, the variable takes its container converted,
        // as an `Any` value converts (TYP-37, ADR-0159).
        let shape = value
            .ty
            .is_open()
            .then(|| super::any_shape::shape_of(&guard.target))
            .flatten();
        let converts = shape
            .clone()
            .and_then(|(shape, named)| converted_variable(&value, (shape, named), &guard.target));
        let mut tested = self.isinstance_test(value, &classes, span);
        if let (Some((shape, named)), TypedExprKind::IsInstance(test)) = (shape, &mut tested.kind) {
            test.always = false;
            test.checks = vec![MemberTest::Container {
                shape,
                classes: Box::new(super::any_shape::class_list(named, span)),
            }];
            test.narrowed = Some(self.narrowing_index(guard.target.clone()));
        }
        let exact = guard.kind == GuardKind::TypeIs;
        if let TypedExprKind::IsInstance(test) = &mut tested.kind {
            // Only `TypeIs` narrows where the call is false.
            if !exact {
                test.otherwise = None;
            }
            test.guard = Some(Box::new(GuardCall {
                call,
                converts,
                exact,
                shown: format!("the {guard} function {name}"),
            }));
        }
        tested
    }
}

/// Returns the store of `variable`'s container converted to `target`, the container `shape`
/// with the classes `named` describes, boxed back as the variable holds it; `None` for a value
/// that is no variable.
fn converted_variable(
    variable: &TypedExpr,
    (shape, named): (String, Vec<TypeObjectOf>),
    target: &Type,
) -> Option<TypedExpr> {
    let (TypedExprKind::Local(symbol) | TypedExprKind::ModuleVariable(symbol)) = variable.kind
    else {
        return None;
    };
    let span = variable.span;
    let made = TypedExpr {
        kind: TypedExprKind::AnyToContainer {
            value: Box::new(variable.clone()),
            shape,
            classes: Box::new(super::any_shape::class_list(named, span)),
        },
        ty: target.clone(),
        span,
    };
    let held = BodyChecker::converted(made, Some(&variable.ty));
    Some(TypedExpr {
        kind: TypedExprKind::Stored {
            target: Box::new(AssignTarget::Name(symbol)),
            value: Box::new(held),
        },
        ty: Type::NoneType,
        span,
    })
}
