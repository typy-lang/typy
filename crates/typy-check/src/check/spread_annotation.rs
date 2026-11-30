//! Reads the annotations of variadic type parameters: `*Ts` among the items of a tuple or the
//! parameters of a `Callable`, and as the type of `*args`; `P` as the parameters of a
//! `Callable`, with `Concatenate[A, P]` before it; and `P.args` and `P.kwargs` as the types of
//! `*args` and `**kwargs` (GEN-06, ADR-0131).

use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, RuleId, Span};
use typy_source::syntax::Expr;

use super::annotation::{AnnotationScope, annotation_type};
use crate::generic::TypeParameterKind;
use crate::types::Type;

/// Returns the types a list of items names, a `*Ts` among them standing for its items: the
/// opaque `*Ts` while a generic body is checked, its types while a copy is.
pub(super) fn items(
    elements: &[&Expr],
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Vec<Type> {
    let mut made = Vec::new();
    for element in elements {
        let Expr::Starred { value, span } = element else {
            made.push(annotation_type(element, scope, diagnostics));
            continue;
        };
        match unpacked(value, *span, scope, diagnostics) {
            Type::Tuple(types) => made.extend(types),
            other => made.push(other),
        }
    }
    made
}

/// Returns the type parameter, or the type argument in a copy, a name in scope stands for
/// when it is a variadic type parameter of `kind`.
fn variadic<'scope>(
    expr: &Expr,
    kind: TypeParameterKind,
    scope: &'scope AnnotationScope<'_>,
) -> Option<&'scope Type> {
    let Expr::Name { id, .. } = expr else {
        return None;
    };
    let found = scope.parameters.get(id.as_str())?;
    let fits = match found {
        Type::Parameter(parameter) => parameter.kind == kind,
        Type::Tuple(_) => kind == TypeParameterKind::TypeTuple,
        Type::Parameters(_) => kind == TypeParameterKind::Parameters,
        _ => false,
    };
    fits.then_some(found)
}

/// Returns what `*value` stands for: a `*Ts`, or the tuple of its types in a copy; any other
/// starred annotation is E0408.
pub(super) fn unpacked(
    value: &Expr,
    span: Span,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Type {
    if let Some(found) = variadic(value, TypeParameterKind::TypeTuple, scope) {
        return found.clone();
    }
    diagnostics.push(
        Diagnostic::new(
            DiagnosticCode::error(408),
            span,
            "`*` in an annotation unpacks a type variable tuple, as `*Ts` of `def f[*Ts]`",
        )
        .with_rule(RuleId::GEN_06),
    );
    Type::Error
}

/// Returns the type of `*args` annotated `*Ts` or `P.args`, or of `**kwargs` annotated
/// `P.kwargs`: the tuple of the types of `*Ts`, or the parameters `P` stands for; `None` for
/// any other annotation, which holds the type of one argument.
pub(super) fn variadic_parameter(
    (annotation, kind): (&Expr, typy_source::syntax::ParameterKind),
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Type> {
    if !kind.is_variadic() {
        return None;
    }
    let keywords = kind == typy_source::syntax::ParameterKind::VarKeyword;
    match annotation {
        // The parser takes `*Ts` only as the type of `*args`.
        Expr::Starred { value, span } => {
            Some(match unpacked(value, *span, scope, diagnostics) {
                Type::Error => Type::Error,
                // The opaque `*Ts` is the one item of the tuple it stands among.
                parameter @ Type::Parameter(_) => Type::Tuple(vec![parameter]),
                types => types,
            })
        }
        Expr::Attribute {
            value, attribute, ..
        } if attribute.name == if keywords { "kwargs" } else { "args" } => {
            variadic(value, TypeParameterKind::Parameters, scope).cloned()
        }
        _ => None,
    }
}

/// Returns what `P.args` or `P.kwargs` names outside the parameter it types, which is
/// E0408, or `None` when the annotation is no such attribute.
pub(super) fn misplaced_attribute(
    annotation: &Expr,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Type> {
    let Expr::Attribute {
        value,
        attribute,
        span,
    } = annotation
    else {
        return None;
    };
    variadic(value, TypeParameterKind::Parameters, scope)?;
    diagnostics.push(
        Diagnostic::new(
            DiagnosticCode::error(408),
            *span,
            format!(
                "`.{}` of a parameter specification types `*args` and `**kwargs` only, as \
                 `*args: P.args, **kwargs: P.kwargs`",
                attribute.name
            ),
        )
        .with_rule(RuleId::GEN_06),
    );
    Some(Type::Error)
}

/// Returns the parameters of `Callable[P, R]` or `Callable[Concatenate[A, P], R]`: the
/// types before `P`, then the opaque `P`, or the parameters it stands for in a copy; `None`
/// when the first item of the `Callable` is neither.
pub(super) fn callable_parameters(
    parameters: &Expr,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Vec<Type>> {
    if let Some(found) = variadic(parameters, TypeParameterKind::Parameters, scope) {
        return Some(vec![found.clone()]);
    }
    let Expr::Subscript { value, index, .. } = parameters else {
        return None;
    };
    if super::annotation::standard_name(value, scope)
        != Some(super::annotation::AnnotationName::Concatenate)
    {
        return None;
    }
    let elements: Vec<&Expr> = match index.as_ref() {
        Expr::Tuple { elements, .. } => elements.iter().collect(),
        single => vec![single],
    };
    let Some((before, spec)) = elements.split_last().and_then(|(last, before)| {
        variadic(last, TypeParameterKind::Parameters, scope).map(|spec| (before, spec))
    }) else {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(408),
                index.span(),
                "`Concatenate` ends with a parameter specification, as `Concatenate[int, P]`",
            )
            .with_rule(RuleId::GEN_06),
        );
        return Some(vec![Type::Error]);
    };
    let mut made = items(before, scope, diagnostics);
    made.push(spec.clone());
    Some(made)
}

/// Returns E0408 for a variadic type parameter named where one type is meant.
pub(super) fn bare(name: &str, found: &Type, span: Span) -> Option<Diagnostic> {
    let message = match found {
        Type::Parameter(parameter) if parameter.kind == TypeParameterKind::TypeTuple => format!(
            "the type variable tuple `{name}` is written unpacked, as `*{name}` among the items \
             of a tuple or as the type of `*args`"
        ),
        Type::Parameter(parameter) if parameter.kind == TypeParameterKind::Parameters => format!(
            "the parameter specification `{name}` names the parameters of a `Callable`, or \
             types `*args: {name}.args, **kwargs: {name}.kwargs`"
        ),
        _ => return None,
    };
    Some(Diagnostic::new(DiagnosticCode::error(408), span, message).with_rule(RuleId::GEN_06))
}

/// Returns true when the annotation of `*args` or `**kwargs` is `*Ts`, `P.args` or
/// `P.kwargs`, which names what the parameter holds rather than one argument's type.
pub(super) fn is_spread(annotation: &Expr) -> bool {
    match annotation {
        Expr::Starred { .. } => true,
        Expr::Attribute {
            attribute, value, ..
        } => {
            matches!(value.as_ref(), Expr::Name { .. })
                && matches!(attribute.name.as_str(), "args" | "kwargs")
        }
        _ => false,
    }
}

/// Returns E0408 for `Concatenate` outside the parameters of a `Callable`.
pub(super) fn misplaced_concatenate(span: Span) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(408),
        span,
        "`Concatenate` lists the parameters of a `Callable`, as \
         `Callable[Concatenate[int, P], str]`",
    )
    .with_rule(RuleId::GEN_06)
}

/// Returns the error type after reporting `*Ts` where one type is meant.
pub(super) fn misplaced_unpacked(
    value: &Expr,
    span: Span,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Type {
    if !unpacked(value, span, scope, diagnostics).has_error() {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(408),
                span,
                "`*Ts` stands among the items of a tuple, the parameters of a `Callable` or as \
                 the type of `*args`",
            )
            .with_rule(RuleId::GEN_06),
        );
    }
    Type::Error
}

/// Returns the type `*args: T` or `**kwargs: T` holds: a tuple or a dict of `T`, or, for
/// `*Ts`, `P.args` and `P.kwargs`, the type the annotation already names.
pub(super) fn packed(
    ty: Type,
    kind: typy_source::syntax::ParameterKind,
    annotation: Option<&Expr>,
) -> Type {
    let spread = matches!(
        ty,
        Type::Tuple(_) | Type::Parameters(_) | Type::Parameter(_) | Type::Error
    ) && annotation.is_some_and(is_spread);
    match kind {
        _ if spread => ty,
        typy_source::syntax::ParameterKind::VarPositional => Type::TupleOf(Box::new(ty)),
        typy_source::syntax::ParameterKind::VarKeyword => {
            Type::Dict(Box::new(Type::Str), Box::new(ty))
        }
        _ => ty,
    }
}

/// Returns the type arguments of a generic class named with `given`: one for each parameter,
/// a `*Ts` taking the tuple of those between the parameters before and after it, or itself
/// when it is given unpacked (GEN-06); `given` as it is for a class without a `*Ts`.
pub(super) fn class_arguments(
    given: &[Type],
    parameters: &[crate::generic::TypeParameter],
) -> Vec<Type> {
    let Some(at) = parameters
        .iter()
        .position(|parameter| parameter.kind == TypeParameterKind::TypeTuple)
    else {
        return given.to_vec();
    };
    let after = parameters.len() - at - 1;
    if given.len() < at + after {
        return given.to_vec();
    }
    let end = given.len() - after;
    let middle = match &given[at..end] {
        [single] if crate::generic::is_unpacked(single) => single.clone(),
        types => Type::Tuple(types.to_vec()),
    };
    let mut made = given[..at].to_vec();
    made.push(middle);
    made.extend_from_slice(&given[end..]);
    made
}
