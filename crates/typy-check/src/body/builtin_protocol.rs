//! Values of built-in types that satisfy a protocol (GEN-17): a value of `list[int]` satisfies
//! a protocol whose members it has, as PEP 544 type checkers read typeshed's classes. Each
//! member is checked as a hidden function that reads or calls it on a value of the type; a
//! value held as the protocol is an object, and the protocol's dispatchers reach its member
//! through the `Any` machinery (TYP-25, ADR-0125).

use typy_diagnostics::Span;
use typy_source::syntax::{BinaryOperator, CompareOperator, Expr, UnaryOperator};

use super::BodyChecker;
use super::hidden_function::{HiddenFunction, positional};
use super::hidden_syntax::Write;
use crate::typed::{ClassId, FunctionId, FunctionSignature};
use crate::types::Type;

/// The binary operators a special method of a protocol may stand for.
const BINARY: [BinaryOperator; 13] = [
    BinaryOperator::Add,
    BinaryOperator::Sub,
    BinaryOperator::Mult,
    BinaryOperator::MatMult,
    BinaryOperator::Div,
    BinaryOperator::Mod,
    BinaryOperator::Pow,
    BinaryOperator::LShift,
    BinaryOperator::RShift,
    BinaryOperator::BitOr,
    BinaryOperator::BitXor,
    BinaryOperator::BitAnd,
    BinaryOperator::FloorDiv,
];

/// The comparisons a special method of a protocol may stand for.
const COMPARISONS: [CompareOperator; 6] = [
    CompareOperator::Eq,
    CompareOperator::NotEq,
    CompareOperator::Lt,
    CompareOperator::LtE,
    CompareOperator::Gt,
    CompareOperator::GtE,
];

/// The special methods a built-in function calls, with the function.
const BY_FUNCTION: [(&str, &str); 10] = [
    ("__len__", "len"),
    ("__iter__", "iter"),
    ("__next__", "next"),
    ("__hash__", "hash"),
    ("__str__", "str"),
    ("__repr__", "repr"),
    ("__bool__", "bool"),
    ("__abs__", "abs"),
    ("__int__", "int"),
    ("__float__", "float"),
];

/// A member of a protocol that a built-in value may have: a method, called with the
/// protocol's parameters after the value, or a property, read.
struct Wanted {
    name: String,
    signature: FunctionSignature,
    property: bool,
}

impl BodyChecker<'_> {
    /// Notes each protocol `expected` names that the values of the built-in type `actual`
    /// satisfy, so a value converts to it where `expected` is the type its place holds.
    pub(super) fn note_builtin_fits(&mut self, actual: &Type, expected: &Type, span: Span) {
        if !is_builtin_value(actual) {
            return;
        }
        for protocol in crate::check::protocols(expected) {
            self.builtin_unsatisfied(actual, protocol.id, span);
        }
    }

    /// Returns why the values of the built-in type `ty` do not satisfy `protocol`, or `None`
    /// when they do, which notes the fit and makes the protocol's arms for built-in values.
    pub(super) fn builtin_unsatisfied(
        &mut self,
        ty: &Type,
        protocol: ClassId,
        span: Span,
    ) -> Option<String> {
        let key = (protocol, ty.clone());
        if let Some((_, known)) = self
            .program
            .protocol_values
            .builtin_reasons
            .iter()
            .find(|(each, _)| *each == key)
        {
            return known.clone();
        }
        let reason = self.builtin_reason(ty, protocol, span);
        if reason.is_none() {
            crate::protocol_fits::note_builtin(ty, protocol);
            self.program
                .protocol_values
                .builtin_types
                .push((ty.clone(), protocol));
            self.make_builtin_arms(protocol, span);
        }
        self.program
            .protocol_values
            .builtin_reasons
            .push((key, reason.clone()));
        reason
    }

    /// Returns why the values of `ty` do not satisfy `protocol`: a member they lack, or one
    /// whose use on such a value TyPy refuses.
    fn builtin_reason(&mut self, ty: &Type, protocol: ClassId, span: Span) -> Option<String> {
        let info = &self.program.classes[protocol.0 as usize];
        if let Some(attribute) = info.attributes.first() {
            return Some(format!(
                "{} has no attribute `{}` to assign",
                ty.with_article(),
                attribute.name
            ));
        }
        let fixed = info
            .static_methods
            .first()
            .or_else(|| info.class_methods.first().map(|(name, _)| name))
            .or_else(|| info.class_variable_members.first().map(|(name, _)| name));
        if let Some(name) = fixed {
            return Some(format!(
                "TyPy reads `{name}` of a protocol through the class of a value, and {} has \
                 none of its own",
                ty.with_article()
            ));
        }
        for wanted in self.wanted_members(protocol) {
            let reason = self.builtin_member(ty, &wanted, span).err().map(|reason| {
                format!(
                    "`{}` does not apply to {}: {reason}",
                    wanted.name,
                    ty.with_article()
                )
            });
            if reason.is_some() {
                return reason;
            }
        }
        None
    }

    /// Returns the members of `protocol` a built-in value may have.
    fn wanted_members(&self, protocol: ClassId) -> Vec<Wanted> {
        let info = &self.program.classes[protocol.0 as usize];
        info.methods
            .iter()
            .filter(|(name, _)| !name.ends_with(".setter"))
            .map(|(name, method)| Wanted {
                name: name.clone(),
                signature: self.program.signatures[method.0 as usize].clone(),
                property: info.properties.contains(name),
            })
            .collect()
    }

    /// Checks the member `wanted` read or called on a value of `ty` as a hidden function and
    /// returns it, or the first error of its body.
    fn builtin_member(
        &mut self,
        ty: &Type,
        wanted: &Wanted,
        span: Span,
    ) -> Result<FunctionId, String> {
        let write = Write { span };
        let (parameters, arguments) = hidden_parameters(write, ty, &wanted.signature);
        let Some(reached) = member_use(write, wanted, arguments) else {
            return Err(
                "TyPy calls a special method of a built-in value only through its operator or \
                 built-in function, and this one has neither"
                    .to_owned(),
            );
        };
        let name = format!("<protocol {} for {ty}>", wanted.name);
        let hidden = HiddenFunction {
            name: &name,
            parameters,
            returns: wanted.signature.returns.clone(),
        };
        self.hidden_function(hidden, &[write.returns(reached)], span)
            .map_err(|found| {
                found
                    .iter()
                    .next()
                    .map_or_else(String::new, |diagnostic| diagnostic.message().to_owned())
            })
    }

    /// Makes, once for `protocol`, the function each of its dispatchers calls for a built-in
    /// value: the member read or called on the value as an `Any` value, which the `Any`
    /// machinery binds by the value's type when the program runs.
    fn make_builtin_arms(&mut self, protocol: ClassId, span: Span) {
        for wanted in self.wanted_members(protocol) {
            let key = (protocol, wanted.name.clone());
            if self.program.protocol_values.builtin_arms.contains_key(&key) {
                continue;
            }
            // A member checked on a built-in type has a use, so the arm has one too; a body
            // TyPy refuses raises `TypeError` in its place.
            let Ok(arm) = self.builtin_member(&Type::Any, &wanted, span) else {
                continue;
            };
            self.program.protocol_values.builtin_arms.insert(key, arm);
        }
    }
}

/// Returns true for a type whose values are built-in objects a protocol may describe.
pub(super) fn is_builtin_value(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Int
            | Type::Float
            | Type::Bool
            | Type::Str
            | Type::Bytes
            | Type::Bytearray
            | Type::Tuple(_)
            | Type::List(_)
            | Type::TupleOf(_)
            | Type::Set(_)
            | Type::Dict(..)
            | Type::Range
    )
}

/// Returns the parameters of a hidden function that uses a member on a value of `ty`, the
/// value first, then the protocol's parameters, with the reads of the protocol's arguments.
fn hidden_parameters(
    write: Write,
    ty: &Type,
    signature: &FunctionSignature,
) -> (Vec<crate::typed::SignatureParameter>, Vec<Expr>) {
    let mut parameters = vec![positional("value", ty.clone())];
    let mut arguments = Vec::new();
    for (position, parameter) in signature.parameters.iter().enumerate().skip(1) {
        let name = format!("argument{position}");
        arguments.push(write.name(&name));
        parameters.push(positional(&name, parameter.ty.clone()));
    }
    (parameters, arguments)
}

/// Returns the use of `wanted` on `value`: the property read, a special method through its
/// operator or built-in function, or the method called; `None` for a special method TyPy
/// does not reach that way.
fn member_use(write: Write, wanted: &Wanted, arguments: Vec<Expr>) -> Option<Expr> {
    let value = write.name("value");
    let name = wanted.name.as_str();
    if wanted.property {
        return Some(write.attribute(value, name));
    }
    let special = name
        .strip_prefix("__")
        .is_some_and(|rest| rest.ends_with("__"));
    if !special {
        return Some(write.call(write.attribute(value, name), arguments));
    }
    let first = arguments.first().cloned();
    if let Some((_, function)) = BY_FUNCTION.iter().find(|(method, _)| *method == name) {
        return Some(write.call_name(function, vec![value]));
    }
    if let Some(operator) = BINARY
        .into_iter()
        .find(|operator| super::operator_method::binary_names(*operator).0 == name)
    {
        return Some(Expr::BinOp {
            left: Box::new(value),
            operator,
            right: Box::new(first?),
            span: write.span,
        });
    }
    if let Some(operator) = COMPARISONS.into_iter().find(|operator| {
        super::operator_method::method_names(*operator).is_some_and(|(each, _, _)| each == name)
    }) {
        return Some(write.compare(value, operator, first?));
    }
    if let Some(operator) = [
        UnaryOperator::Invert,
        UnaryOperator::UAdd,
        UnaryOperator::USub,
    ]
    .into_iter()
    .find(|operator| super::operator_method::unary_name(*operator) == Some(name))
    {
        return Some(Expr::UnaryOp {
            operator,
            operand: Box::new(value),
            span: write.span,
        });
    }
    match name {
        "__contains__" => Some(write.compare(first?, CompareOperator::In, value)),
        "__getitem__" => Some(write.subscript(value, first?)),
        _ => None,
    }
}
