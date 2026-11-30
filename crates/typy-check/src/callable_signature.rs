//! The parameters a parameter specification stands for, each with its name, how a call passes
//! it and its default, which a `Callable` made from it keeps, so a call through the value takes
//! keywords and leaves defaults out as CPython lets it (GEN-06, ADR-0131).

use std::hash::{Hash, Hasher};

use typy_source::syntax::ParameterKind;

use crate::typed::{SignatureParameter, TypedConstant};
use crate::types::Type;

/// One parameter of a `Callable` that a parameter specification gave.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CallableParameter {
    /// Its name; a parameter a `Callable[[A], R]` gives by position only has none a call can
    /// write, so its name holds a space.
    pub name: String,
    /// How a call passes it.
    pub kind: ParameterKind,
    /// Its type, as a signature holds it: the tuple of `*args`, the dict of `**kwargs`.
    pub ty: Type,
    /// Its default, which a call that leaves it out passes.
    pub default: Option<DefaultValue>,
}

/// A parameter's default, compared bit for bit so a type that holds one is a key.
#[derive(Clone, Debug)]
pub struct DefaultValue(pub TypedConstant);

impl PartialEq for DefaultValue {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (TypedConstant::Float(one), TypedConstant::Float(two)) => {
                one.to_bits() == two.to_bits()
            }
            (one, two) => one == two,
        }
    }
}

impl Eq for DefaultValue {}

impl Hash for DefaultValue {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match &self.0 {
            TypedConstant::None => 0.hash(state),
            TypedConstant::Bool(value) => value.hash(state),
            TypedConstant::Int(digits) => digits.hash(state),
            TypedConstant::Float(value) => value.to_bits().hash(state),
            TypedConstant::Str(text) => text.hash(state),
            TypedConstant::StrPoints(points) => points.hash(state),
            TypedConstant::Bytes(bytes) => bytes.hash(state),
        }
    }
}

impl CallableParameter {
    /// Returns the parameter of a function's signature.
    #[must_use]
    pub fn of(parameter: &SignatureParameter) -> Self {
        Self {
            name: parameter.name.clone(),
            kind: parameter.kind,
            ty: parameter.ty.clone(),
            default: parameter.default.clone().map(DefaultValue),
        }
    }

    /// Returns a parameter that a call passes by position only, at `position`.
    #[must_use]
    pub fn positional(position: usize, ty: Type) -> Self {
        Self {
            name: format!("<{position}>"),
            kind: ParameterKind::PositionalOnly,
            ty,
            default: None,
        }
    }

    /// Returns the parameter of a function's signature it is.
    #[must_use]
    pub fn signature_parameter(&self) -> SignatureParameter {
        SignatureParameter {
            name: self.name.clone(),
            ty: self.ty.clone(),
            default: self.default.as_ref().map(|default| default.0.clone()),
            default_call: None,
            kind: self.kind,
        }
    }

    /// Returns the parameter with each type in it rewritten by `each`.
    #[must_use]
    pub fn mapped(&self, each: &mut dyn FnMut(&Type) -> Type) -> Self {
        Self {
            ty: each(&self.ty),
            ..self.clone()
        }
    }
}

/// Writes a function value that keeps its signature, `def (name: str) -> str`, or the
/// parameters a `P` stands for, `(name: str)`.
pub(crate) fn write(ty: &Type, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match ty {
        Type::SignedCallable {
            parameters,
            returns,
        } => write!(formatter, "def ({}) -> {returns}", written(parameters)),
        Type::Parameters(parameters) => write!(formatter, "({})", written(parameters)),
        other => write!(formatter, "{other}"),
    }
}

/// Writes the parameters as a `def` writes them, such as `name: str, end: str = '!'`.
pub(crate) fn written(parameters: &[CallableParameter]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut keyword_only = false;
    for parameter in parameters {
        let ty = match (&parameter.kind, &parameter.ty) {
            (ParameterKind::VarPositional, Type::TupleOf(item))
            | (ParameterKind::VarKeyword, Type::Dict(_, item)) => item.to_string(),
            (_, other) => other.to_string(),
        };
        let part = match parameter.kind {
            ParameterKind::PositionalOnly if parameter.name.contains('<') => ty,
            ParameterKind::VarPositional => {
                keyword_only = true;
                format!("*{}: {ty}", parameter.name)
            }
            ParameterKind::VarKeyword => format!("**{}: {ty}", parameter.name),
            ParameterKind::KeywordOnly if !keyword_only => {
                keyword_only = true;
                parts.push("*".to_owned());
                format!("{}: {ty}", parameter.name)
            }
            _ => format!("{}: {ty}", parameter.name),
        };
        let default = parameter
            .default
            .as_ref()
            .map(|_| " = ...")
            .unwrap_or_default();
        parts.push(format!("{part}{default}"));
    }
    parts.join(", ")
}

/// How a copy's signature spells out a variadic type parameter, which its body reads by the
/// names the generic function wrote (GEN-06, ADR-0131).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Spread {
    /// `*args: *Ts` became positional-only parameters, one for each type, and `args` is the
    /// tuple of them.
    Tuple {
        /// The name of `*args`.
        name: String,
        /// The names of the parameters, in order.
        parameters: Vec<String>,
    },
    /// `*args: P.args, **kwargs: P.kwargs` became the parameters `P` stands for, which a call
    /// with `*args, **kwargs` passes on.
    Signature {
        /// The names of `*args` and `**kwargs`.
        args: String,
        kwargs: String,
        /// The parameters, in order.
        parameters: Vec<CallableParameter>,
    },
}

/// Returns the name a copy gives the parameter at `position` of `*name: *Ts`, which no
/// program writes.
fn tuple_parameter(name: &str, position: usize) -> String {
    format!("<{name} {position}>")
}

/// Returns `signature` with `*args: *Ts` and `*args: P.args, **kwargs: P.kwargs` spelled out
/// for the types and the parameters a copy gives them, and how it did; any other signature
/// as it is.
pub(crate) fn expanded(
    signature: crate::typed::FunctionSignature,
) -> (crate::typed::FunctionSignature, Option<Spread>) {
    let mut parameters: Vec<SignatureParameter> = Vec::new();
    let mut spread = None;
    for parameter in &signature.parameters {
        match (&parameter.kind, &parameter.ty) {
            (ParameterKind::VarPositional, Type::Tuple(items))
                if !items.iter().any(crate::generic::is_unpacked) =>
            {
                let names: Vec<String> = (0..items.len())
                    .map(|position| tuple_parameter(&parameter.name, position))
                    .collect();
                for (name, ty) in names.iter().zip(items) {
                    parameters.push(SignatureParameter {
                        name: name.clone(),
                        ty: ty.clone(),
                        default: None,
                        default_call: None,
                        kind: ParameterKind::PositionalOnly,
                    });
                }
                spread = Some(Spread::Tuple {
                    name: parameter.name.clone(),
                    parameters: names,
                });
            }
            (ParameterKind::VarPositional, Type::Parameters(named)) => {
                parameters.extend(named.iter().map(CallableParameter::signature_parameter));
                let kwargs = signature
                    .parameters
                    .iter()
                    .find(|each| each.kind == ParameterKind::VarKeyword)
                    .map(|each| each.name.clone())
                    .unwrap_or_default();
                spread = Some(Spread::Signature {
                    args: parameter.name.clone(),
                    kwargs,
                    parameters: named.clone(),
                });
            }
            (ParameterKind::VarKeyword, Type::Parameters(_)) => {}
            _ => parameters.push(parameter.clone()),
        }
    }
    let Some(spread) = spread else {
        return (signature, None);
    };
    // The keyword-only parameters stay after every positional one, as a call binds them.
    parameters.sort_by_key(|parameter| match parameter.kind {
        ParameterKind::PositionalOnly | ParameterKind::Normal => 0,
        ParameterKind::VarPositional => 1,
        ParameterKind::KeywordOnly => 2,
        ParameterKind::VarKeyword => 3,
    });
    (
        crate::typed::FunctionSignature {
            parameters,
            returns: signature.returns,
        },
        Some(spread),
    )
}

#[cfg(test)]
mod tests;
