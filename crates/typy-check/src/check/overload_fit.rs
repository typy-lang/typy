//! Whether an `@overload` signature fits its implementation, and how a call of the
//! implementation reads it (TYP-29, ADR-0112).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::ParameterKind;

use crate::typed::{FunctionSignature, SignatureParameter};
use crate::types::Type;

/// How a call of an implementation reads one of its overloads: the overload's parameters,
/// each with the default of the implementation's parameter that takes it, and the position
/// of that parameter in the implementation's signature.
pub(crate) struct OverloadView {
    pub(crate) signature: FunctionSignature,
    pub(crate) positions: Vec<usize>,
}

/// Returns how calls read `overload` as a call of the generic `implementation`, whose own
/// type parameters are `parameters`, as `fit` does: each type parameter stands for the type
/// the overload gives it, or itself for one the overload gives none (TYP-35).
pub(crate) fn fit_generic(
    overload: &FunctionSignature,
    implementation: &FunctionSignature,
    parameters: &[crate::generic::TypeParameter],
) -> Result<OverloadView, String> {
    let Some(owner) = parameters.first().map(|parameter| parameter.owner) else {
        return fit(overload, implementation);
    };
    let mut solved = vec![None; parameters.len()];
    for (own, given) in typed_pairs(overload, implementation) {
        crate::generic::infer(&own, &given, owner, &mut solved);
    }
    crate::generic::infer(
        &implementation.returns,
        &overload.returns,
        owner,
        &mut solved,
    );
    let arguments: Vec<Type> = solved
        .into_iter()
        .zip(parameters)
        .map(|(solution, parameter)| solution.unwrap_or_else(|| Type::parameter(parameter.clone())))
        .collect();
    let held = FunctionSignature {
        parameters: implementation
            .parameters
            .iter()
            .map(|parameter| crate::typed::SignatureParameter {
                ty: parameter.ty.substituted(owner, &arguments),
                ..parameter.clone()
            })
            .collect(),
        returns: implementation.returns.substituted(owner, &arguments),
    };
    fit(overload, &held)
}

/// Returns how calls read `overload` as a call of `implementation`, or why the
/// implementation does not take what the overload does: each of the overload's parameters
/// is the implementation's of the same name, in the same order and passed alike, or for a
/// positional-only one the positional parameter or `*args` in its place, whose type holds
/// the overload's; each parameter the overload leaves out, or lets a call leave out,
/// has a default in the implementation; and the implementation's result holds the
/// overload's.
pub(crate) fn fit(
    overload: &FunctionSignature,
    implementation: &FunctionSignature,
) -> Result<OverloadView, String> {
    let mut positions = Vec::with_capacity(overload.parameters.len());
    let mut parameters = Vec::with_capacity(overload.parameters.len());
    let mut next = 0;
    for parameter in &overload.parameters {
        let Some(at) = place(implementation, next, parameter) else {
            return Err(format!(
                "the implementation has no parameter `{}` in that place",
                parameter.name
            ));
        };
        if let Some(skipped) = implementation.parameters[next..at]
            .iter()
            .find(|own| !may_be_left_out(own))
        {
            return Err(format!(
                "it leaves out `{}`, which has no default in the implementation",
                skipped.name
            ));
        }
        let own = &implementation.parameters[at];
        let into_args = takes_into_args(own, parameter);
        if !passed_alike(own, parameter) {
            return Err(format!(
                "it passes `{}` otherwise than the implementation does",
                parameter.name
            ));
        }
        let optional = parameter.default.is_some() || parameter.default_call.is_some();
        // `*args` holds only the values a call gives, so it has no default to stand in for one
        // a call leaves out.
        if optional && (into_args || !may_be_left_out(own)) {
            return Err(format!(
                "a call may leave out `{}`, which has no default in the implementation",
                parameter.name
            ));
        }
        // `*args` and `**kwargs` hold values each of the other's item type.
        let (given, held) = if parameter.kind == own.kind && own.kind.is_variadic() {
            (held_type(parameter), held_type(own))
        } else if into_args {
            (&parameter.ty, held_type(own))
        } else {
            (&parameter.ty, &own.ty)
        };
        if !(given.is_assignable_to(held) || (at == 0 && names_a_copy(parameter, own))) {
            return Err(format!(
                "its `{}: {}` is not held by the implementation's `{}: {}`",
                parameter.name, parameter.ty, own.name, own.ty
            ));
        }
        parameters.push(SignatureParameter {
            name: parameter.name.clone(),
            ty: parameter.ty.clone(),
            default: if optional { own.default.clone() } else { None },
            default_call: if optional {
                own.default_call.clone()
            } else {
                None
            },
            kind: parameter.kind,
        });
        positions.push(at);
        // `*args` takes each positional value left, so it stays the next place.
        next = if into_args { at } else { at + 1 };
    }
    if let Some(left) = implementation.parameters[next..]
        .iter()
        .find(|own| !may_be_left_out(own))
    {
        return Err(format!(
            "it leaves out `{}`, which has no default in the implementation",
            left.name
        ));
    }
    if !overload.returns.is_assignable_to(&implementation.returns) {
        return Err(format!(
            "its result, {}, is not one the implementation's {} holds",
            overload.returns, implementation.returns
        ));
    }
    Ok(OverloadView {
        signature: FunctionSignature {
            parameters,
            returns: overload.returns.clone(),
        },
        positions,
    })
}

/// Returns the implementation's parameter from `next` on that takes the overload's
/// `parameter`: the one of the same name, or for a positional-only one, which a call passes
/// by its place, the positional parameter in that place, whatever its name, or `*args`
/// (TYP-35).
fn place(
    implementation: &FunctionSignature,
    next: usize,
    parameter: &SignatureParameter,
) -> Option<usize> {
    if by_place(parameter) {
        let own = implementation.parameters.get(next)?;
        return matches!(
            own.kind,
            ParameterKind::PositionalOnly | ParameterKind::Normal | ParameterKind::VarPositional
        )
        .then_some(next);
    }
    implementation.parameters[next..]
        .iter()
        .position(|own| own.name == parameter.name)
        .map(|offset| next + offset)
}

fn by_place(parameter: &SignatureParameter) -> bool {
    parameter.kind == ParameterKind::PositionalOnly
}

/// Returns true when the implementation's `own` takes the overload's `parameter` as the
/// overload passes it: alike, by its place for a positional-only one, or by its name for a
/// keyword-only one that `own` also takes by position.
fn passed_alike(own: &SignatureParameter, parameter: &SignatureParameter) -> bool {
    own.kind == parameter.kind
        || by_place(parameter)
        || (parameter.kind == ParameterKind::KeywordOnly && own.kind == ParameterKind::Normal)
}

/// Returns true when the overload's `parameter`, its `self`, names a copy of the generic
/// class whose instance the implementation's `own` is, as an overload of `__init__` may to
/// give the copy its calls make (ADR-0141).
fn names_a_copy(parameter: &SignatureParameter, own: &SignatureParameter) -> bool {
    match (&parameter.ty, &own.ty) {
        (Type::Instance(named), Type::Instance(instance)) => {
            // The generic class's own instance names no copy; a copy names the class.
            let root = instance
                .generic
                .as_ref()
                .map_or(instance.id, |(root, _)| *root);
            named
                .generic
                .as_ref()
                .is_some_and(|(named_root, _)| *named_root == root)
        }
        _ => false,
    }
}

/// Returns true when the overload's `parameter` is one value of the implementation's
/// `*args`, `own`.
fn takes_into_args(own: &SignatureParameter, parameter: &SignatureParameter) -> bool {
    own.kind == ParameterKind::VarPositional && parameter.kind != ParameterKind::VarPositional
}

/// Returns the type of one value a parameter takes: an item of `*args` or a value of
/// `**kwargs`, and the parameter's type for any other.
pub(crate) fn held_type(own: &SignatureParameter) -> &Type {
    match (&own.kind, &own.ty) {
        (ParameterKind::VarPositional, Type::TupleOf(item)) => item,
        (ParameterKind::VarKeyword, Type::Dict(_, value)) => value,
        (_, ty) => ty,
    }
}

/// Returns each of the overload's parameter types with the type of the implementation's
/// parameter that takes it, one value of `*args` for one `*args` takes, so a generic
/// implementation's type parameters are solved from the overload's.
pub(crate) fn typed_pairs(
    overload: &FunctionSignature,
    implementation: &FunctionSignature,
) -> Vec<(Type, Type)> {
    let mut pairs = Vec::with_capacity(overload.parameters.len());
    let mut next = 0;
    for parameter in &overload.parameters {
        let Some(at) = place(implementation, next, parameter) else {
            continue;
        };
        let own = &implementation.parameters[at];
        let into_args = takes_into_args(own, parameter);
        let held = if into_args { held_type(own) } else { &own.ty };
        pairs.push((held.clone(), parameter.ty.clone()));
        next = if into_args { at } else { at + 1 };
    }
    pairs
}

/// Returns whether a call may leave out a parameter: one with a default, `*args` and
/// `**kwargs`.
fn may_be_left_out(parameter: &SignatureParameter) -> bool {
    parameter.default.is_some()
        || parameter.default_call.is_some()
        || matches!(
            parameter.kind,
            ParameterKind::VarPositional | ParameterKind::VarKeyword
        )
}

/// Returns the signature an overload's body is checked with, as the implementation's body
/// sees its parameters: each of the overload's type, each other the implementation's, and
/// the overload's result.
pub(crate) fn body_signature(
    view: &OverloadView,
    implementation: &FunctionSignature,
) -> FunctionSignature {
    let mut parameters = implementation.parameters.clone();
    let mut values: Vec<(usize, Vec<Type>)> = Vec::new();
    for (parameter, at) in view.signature.parameters.iter().zip(&view.positions) {
        // The body runs with the instance its class's `__init__` makes.
        if *at == 0 && names_a_copy(parameter, &parameters[0]) {
            continue;
        }
        // `*args` or `**kwargs` of `object` or `Any` values holds them as objects, whatever
        // their types (ADR-0142).
        if parameters[*at].kind.is_variadic() && held_type(&parameters[*at]).is_open() {
            continue;
        }
        if !takes_into_args(&parameters[*at], parameter) {
            parameters[*at].ty = parameter.ty.clone();
            continue;
        }
        match values.iter_mut().find(|(place, _)| place == at) {
            Some((_, types)) => types.push(parameter.ty.clone()),
            None => values.push((*at, vec![parameter.ty.clone()])),
        }
    }
    // `*args` that takes the overload's values holds values of their types, any number of
    // them, so the body reads it as it reads any `*args`.
    for (at, types) in values {
        parameters[at].ty = Type::TupleOf(Box::new(Type::union(types)));
    }
    FunctionSignature {
        parameters,
        returns: view.signature.returns.clone(),
    }
}

/// Returns E0432 for an overload the implementation does not take, and why.
pub(crate) fn unfit(name: &str, position: usize, reason: &str, span: Span) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(432),
        span,
        format!(
            "overload {} of `{name}` does not fit its implementation: {reason}",
            position + 1
        ),
    )
    .with_rule(RuleId::TYP_29)
    .with_help(
        "give the implementation each overload's parameters, by name and in order, with \
         types that hold the overload's and defaults where the overload's may be left out",
    )
}

#[cfg(test)]
mod tests;
