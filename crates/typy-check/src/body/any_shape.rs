//! The shape that describes a container of declared item types to the runtime, which converts
//! an `Any` value to it (TYP-25, ADR-0127). The runtime's `any_container::convert` reads it.

use typy_diagnostics::Span;

use crate::typed::{TypedExpr, TypedExprKind};
use crate::types::{Type, TypeObjectOf};

/// Returns `value`, an `Any` value, converted to `target`, a list, a set, a dict or a
/// `tuple[T, ...]` whose item types the runtime can test, or gives back the value for any
/// other type.
pub(super) fn container_from_any(value: TypedExpr, target: &Type) -> Result<TypedExpr, TypedExpr> {
    let mut shape = String::new();
    let mut classes = Vec::new();
    if !container(target, &mut shape, &mut classes) {
        return Err(value);
    }
    let span = value.span;
    let classes = class_list(classes, span);
    Ok(TypedExpr {
        kind: TypedExprKind::AnyToContainer {
            value: Box::new(value),
            shape,
            classes: Box::new(classes),
        },
        ty: target.clone(),
        span,
    })
}

/// Writes the shape of a container type, and returns false for any other type, or one with
/// an item type the runtime cannot test.
fn container(ty: &Type, shape: &mut String, classes: &mut Vec<TypeObjectOf>) -> bool {
    match ty {
        Type::List(item) | Type::Set(item) | Type::TupleOf(item) => {
            shape.push(match ty {
                Type::List(_) => 'L',
                Type::Set(_) => 'S',
                _ => 'T',
            });
            item_shape(item, shape, classes)
        }
        Type::Dict(key, value) => {
            shape.push('D');
            item_shape(key, shape, classes) && item_shape(value, shape, classes)
        }
        _ => false,
    }
}

/// Writes the shape of an item type, and returns false for one the runtime cannot test, such
/// as a union of several types or a fixed tuple.
fn item_shape(item: &Type, shape: &mut String, classes: &mut Vec<TypeObjectOf>) -> bool {
    let letter = match item {
        Type::Int => 'i',
        Type::Float => 'f',
        Type::Bool => 'b',
        Type::NoneType => 'n',
        Type::Str => 's',
        Type::Bytes => 'y',
        Type::Any | Type::Object => 'a',
        Type::Instance(_) | Type::Exception(_) => {
            let Some(of) = super::each_member::member_class(item) else {
                return false;
            };
            shape.push('c');
            shape.push_str(&classes.len().to_string());
            shape.push('.');
            classes.push(of);
            return true;
        }
        Type::Optional(inner)
            if !matches!(
                **inner,
                Type::Optional(_) | Type::NoneType | Type::Any | Type::Object
            ) =>
        {
            shape.push('o');
            return item_shape(inner, shape, classes);
        }
        other => return container(other, shape, classes),
    };
    shape.push(letter);
    true
}

/// Returns the shape of `target`, a list, a set, a dict or a `tuple[T, ...]` whose item types
/// the runtime can test, with the classes it names; `None` for any other type. A guard of
/// such a type narrows a value the shape's test finds it to be (TYP-37, ADR-0159).
pub(crate) fn shape_of(target: &Type) -> Option<(String, Vec<TypeObjectOf>)> {
    let mut shape = String::new();
    let mut classes = Vec::new();
    container(target, &mut shape, &mut classes).then_some((shape, classes))
}

/// Returns a list display of the type objects a shape names.
pub(super) fn class_list(classes: Vec<TypeObjectOf>, span: Span) -> TypedExpr {
    let items = classes
        .into_iter()
        .map(|of| TypedExpr {
            kind: TypedExprKind::TypeObject(Box::new(of.clone())),
            ty: TypeObjectOf::type_of(Some(of)),
            span,
        })
        .collect();
    TypedExpr {
        kind: TypedExprKind::List(items),
        ty: Type::List(Box::new(TypeObjectOf::type_of(None))),
        span,
    }
}
