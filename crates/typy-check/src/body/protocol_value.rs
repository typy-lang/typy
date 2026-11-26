//! Protocol values: a protocol as the type of a variable, an attribute, a result or a container
//! item holds an instance of a class that satisfies it, as an object; a member call or an
//! attribute read on one calls a dispatcher, whose body is written once every module is checked
//! (GEN-10, ADR-0041).

use std::collections::{BTreeMap, BTreeSet};

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::Identifier;

use super::{BodyChecker, Program};
use crate::typed::{Argument, AssignTarget, ClassId, FunctionId, TypedExpr, TypedExprKind};
use crate::types::Type;

/// What the program knows of protocol values.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProtocolValues {
    /// Each pair of a class and a protocol it satisfies.
    pub(crate) fits: BTreeSet<(ClassId, ClassId)>,
    /// What the instances of each iterator or iterable class are (TYP-20).
    pub(crate) iterations: std::collections::BTreeMap<ClassId, crate::iterator_fits::Iteration>,
    /// The copy of each method with type parameters that a dispatcher's arm calls, by class,
    /// protocol and name: one whose parameter names a protocol, which takes the protocol's
    /// values in the copy (GEN-17).
    pub(crate) arm_methods: BTreeMap<(ClassId, ClassId, String), FunctionId>,
    /// Each built-in type whose values satisfy a protocol, with the protocol (GEN-17).
    pub(crate) builtin_types: Vec<(Type, ClassId)>,
    /// Why the values of a built-in type do not satisfy a protocol, or `None` when they do, by
    /// protocol and type, once asked (GEN-17).
    pub(crate) builtin_reasons: Vec<((ClassId, Type), Option<String>)>,
    /// The function a dispatcher calls for a built-in value, by protocol and member: the
    /// member read or called through an `Any` value (GEN-17, ADR-0125).
    pub(crate) builtin_arms: BTreeMap<(ClassId, String), FunctionId>,
    /// What each dispatcher reaches (GEN-17).
    pub(crate) members: BTreeMap<FunctionId, super::protocol_dispatcher::Member>,
    /// The dispatcher of each member read through a protocol value, by protocol and name.
    pub(crate) dispatchers: BTreeMap<(ClassId, String), FunctionId>,
    /// Each method read through a protocol value as a value, by protocol and name (FUN-09).
    pub(crate) method_values: BTreeSet<(ClassId, String)>,
    /// The method of each class such a read binds, by protocol and name, the least derived
    /// class first, once every module is checked.
    pub(crate) bound_methods: BTreeMap<(ClassId, String), Vec<(ClassId, FunctionId)>>,
    /// The adapter of each class's method to the signature of a method a value reads, a
    /// protocol's or a base's, by the method and that signature's method (FUN-09).
    pub(crate) adapters: BTreeMap<(FunctionId, FunctionId), FunctionId>,
    /// Each method read through a protocol value where a `Callable` takes it through an
    /// adapter, by the name its value binds by (FUN-19).
    pub(crate) adapted_reads: BTreeMap<String, super::protocol_method_value::AdaptedRead>,
}

impl Program {
    /// Notes each class that satisfies each protocol of the program, among `classes`, or among
    /// every class when `classes` is `None`. A pair whose class's attribute types are not all
    /// known is looked at again the next time.
    pub(crate) fn note_protocol_fits(&mut self, classes: Option<&[ClassId]>) {
        let protocols: Vec<ClassId> = self
            .classes
            .iter()
            .map(|info| info.id)
            .filter(|class| self.is_protocol(*class))
            .collect();
        if protocols.is_empty() {
            return;
        }
        let candidates: Vec<ClassId> = match classes {
            Some(classes) => classes.to_vec(),
            None => self.classes.iter().map(|info| info.id).collect(),
        };
        for class in candidates {
            if self.is_opaque_class(class) || self.exception(class).is_some() {
                continue;
            }
            for protocol in &protocols {
                let pair = (class, *protocol);
                if self.protocol_values.fits.contains(&pair) {
                    continue;
                }
                // A protocol may name itself in its methods' signatures, so the pair is
                // assumed while it is checked (GEN-17).
                crate::protocol_fits::note(class, *protocol);
                if self.class_unsatisfied(class, *protocol).is_none() {
                    self.protocol_values.fits.insert(pair);
                    self.copy_arm_methods(class, *protocol);
                } else {
                    crate::protocol_fits::forget(class, *protocol);
                }
            }
        }
    }
}

impl Program {
    /// Makes the copy of each method of `class` with type parameters that a dispatcher of
    /// `protocol` calls, for the types the protocol's method passes it (GEN-17).
    fn copy_arm_methods(&mut self, class: ClassId, protocol: ClassId) {
        let wanted = self.classes[protocol.0 as usize].methods.clone();
        for (name, wanted_id) in wanted {
            let Some(method) = self.method(class, &name) else {
                continue;
            };
            if self.generic(method).is_none() {
                continue;
            }
            let operands: Vec<Type> = self.signatures[wanted_id.0 as usize]
                .parameters
                .iter()
                .skip(1)
                .map(|parameter| parameter.ty.clone())
                .collect();
            let copy = self.slot_copy(class, method, &operands);
            self.protocol_values
                .arm_methods
                .insert((class, protocol, name), copy);
        }
    }
}

impl BodyChecker<'_> {
    /// Reads `object.name` on a protocol value: a call of the attribute's getter dispatcher.
    pub(super) fn protocol_attribute(
        &mut self,
        object: TypedExpr,
        protocol: ClassId,
        attribute: &Identifier,
        span: Span,
    ) -> TypedExpr {
        let info = &self.program.classes[protocol.0 as usize];
        // An attribute, a property and a class variable are read through their dispatchers
        // (GEN-17).
        let read = info.attribute(&attribute.name).is_some()
            || info.properties.contains(&attribute.name)
            || info
                .class_variable_members
                .iter()
                .any(|(each, _)| *each == attribute.name);
        let getter = self
            .program
            .dispatcher(protocol, &attribute.name)
            .filter(|_| read);
        let Some(getter) = getter else {
            if let Some(method) = info.method(&attribute.name) {
                return self.protocol_method_value(object, (protocol, method), attribute, span);
            }
            let message = format!("`{}` has no attribute `{}`", info.name, attribute.name);
            return self.error(
                Diagnostic::new(DiagnosticCode::error(414), attribute.span, message)
                    .with_rule(RuleId::GEN_10),
                span,
            );
        };
        let returns = self.program.signatures[getter.0 as usize].returns.clone();
        Self::typed(
            TypedExprKind::Call {
                function: getter,
                arguments: vec![Argument {
                    passed: crate::typed::Passed::Position,
                    parameter: 0,
                    value: object,
                }],
                dispatch: false,
            },
            returns,
            span,
        )
    }
}

impl BodyChecker<'_> {
    /// Returns `object.name = value` through a protocol value, `object` being `value`
    /// checked: a call of the attribute's setter dispatcher, which assigns the attribute of the
    /// object's class (GEN-17); `None` after reporting a member that is no attribute or a value
    /// of another type.
    pub(super) fn protocol_attribute_target(
        &mut self,
        (object, protocol): (TypedExpr, ClassId),
        attribute: &Identifier,
        ty: &Type,
        span: Span,
    ) -> Option<AssignTarget> {
        let info = &self.program.classes[protocol.0 as usize];
        let name = info.name.clone();
        // A property with a setter is assigned through the setter's dispatcher (GEN-17).
        let (declared, setter) = if info.properties.contains(&attribute.name) {
            let setter = self
                .program
                .dispatcher(protocol, &format!("{}.setter", attribute.name));
            let getter = self.program.dispatcher(protocol, &attribute.name);
            let declared =
                getter.map(|getter| self.program.signatures[getter.0 as usize].returns.clone());
            (declared, setter)
        } else {
            let declared = info
                .attribute(&attribute.name)
                .and_then(|index| info.attributes[index].ty.clone());
            (
                declared,
                self.program.setter_dispatcher(protocol, &attribute.name),
            )
        };
        let (Some(declared), Some(setter)) = (declared, setter) else {
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(414),
                    attribute.span,
                    format!("`{name}` has no attribute `{}` to assign", attribute.name),
                )
                .with_rule(RuleId::GEN_17),
            );
            return None;
        };
        if !ty.is_assignable_to(&declared) {
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(402),
                    span,
                    format!(
                        "the attribute `{name}.{}` is {declared} and is assigned {}",
                        attribute.name,
                        ty.with_article()
                    ),
                )
                .with_rule(RuleId::TYP_03),
            );
            return None;
        }
        Some(AssignTarget::Property {
            object: Box::new(object),
            setter,
            value: ty.clone(),
        })
    }

    /// Returns why a value of type `actual` cannot be held where `expected`, a protocol or a
    /// type that holds one, is wanted, for the help of the report that refuses it.
    pub(super) fn protocol_help(&self, actual: &Type, expected: &Type) -> Option<String> {
        let protocol = match expected {
            Type::Instance(class) if class.protocol => class.id,
            Type::Optional(inner) => return self.protocol_help(actual, inner),
            Type::Union(members) => {
                return members
                    .iter()
                    .find_map(|member| self.protocol_help(actual, member));
            }
            _ => return None,
        };
        let name = &self.program.classes[protocol.0 as usize].name;
        match actual {
            Type::Instance(class) if !class.protocol => self
                .program
                .class_unsatisfied(class.id, protocol)
                .map(|(reason, _)| format!("it does not satisfy the protocol `{name}`: {reason}")),
            Type::Error | Type::Instance(_) | Type::Union(_) | Type::Optional(_) => None,
            // A built-in value's reason was found where it was converted (GEN-17).
            other => {
                let known = self
                    .program
                    .protocol_values
                    .builtin_reasons
                    .iter()
                    .find(|((each, ty), _)| *each == protocol && ty == other)
                    .and_then(|(_, reason)| reason.clone());
                Some(match known {
                    Some(reason) => format!("it does not satisfy the protocol `{name}`: {reason}"),
                    None => format!(
                        "{} does not satisfy the protocol `{name}`, whose members a class or a \
                         built-in type has",
                        other.with_article()
                    ),
                })
            }
        }
    }
}
