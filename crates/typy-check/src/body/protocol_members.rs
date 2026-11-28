//! The members of a protocol other than its instance methods and attributes (GEN-17): a
//! property, which an attribute or a property of the class satisfies; a static method and a
//! class method, which one of the same kind with a signature that takes every call satisfies;
//! and a class variable, which a class variable of the same type satisfies.

use super::Program;
use crate::typed::{ClassId, FunctionSignature, SignatureParameter};
use crate::types::Type;

impl Program {
    /// Returns the first member of `protocol` other than an instance method or an attribute
    /// that `class` lacks or has otherwise, with whether every type the check read was known.
    pub(super) fn other_members_unmet(
        &self,
        class: ClassId,
        protocol: ClassId,
    ) -> Option<(String, bool)> {
        let wanted = &self.classes[protocol.0 as usize];
        let name = &self.classes[class.0 as usize].name;
        for property in &wanted.properties {
            if let Some(unmet) = self.property_unmet(class, protocol, property) {
                return Some(unmet);
            }
        }
        for static_method in &wanted.static_methods {
            let Some(wanted_id) = wanted.method(static_method) else {
                continue;
            };
            let found = self
                .method(class, static_method)
                .filter(|_| self.static_in_chain(class, static_method));
            let Some(found) = found else {
                return Some((
                    format!("`{name}` has no static method `{static_method}`"),
                    true,
                ));
            };
            let (own, given) = (
                with_receiver(&self.signatures[found.0 as usize]),
                with_receiver(&self.signatures[wanted_id.0 as usize]),
            );
            let candidate = self.instance_type(class);
            if let Some(reason) = super::protocol::incompatible(&own, &given, &candidate) {
                return Some((
                    format!("its static method `{name}.{static_method}` {reason}"),
                    true,
                ));
            }
        }
        for (class_method, wanted_id) in &wanted.class_methods {
            let Some(found) = self.class_method_of(class, class_method) else {
                return Some((
                    format!("`{name}` has no class method `{class_method}`"),
                    true,
                ));
            };
            let (own, given) = (
                &self.signatures[found.0 as usize],
                &self.signatures[wanted_id.0 as usize],
            );
            let candidate = self.instance_type(class);
            if let Some(reason) = super::protocol::incompatible(own, given, &candidate) {
                return Some((
                    format!("its class method `{name}.{class_method}` {reason}"),
                    true,
                ));
            }
        }
        for (variable, ty) in &wanted.class_variable_members {
            match self.class_variable_type(class, variable) {
                None => {
                    return Some((format!("`{name}` has no class variable `{variable}`"), true));
                }
                Some(Type::Error) => {
                    return Some((
                        format!("the type of `{name}.{variable}` is not known yet"),
                        false,
                    ));
                }
                Some(found) if !found.matches(ty) => {
                    return Some((
                        format!(
                            "its class variable `{name}.{variable}` is {}, and the protocol's is \
                             {}",
                            found.with_article(),
                            ty.with_article()
                        ),
                        true,
                    ));
                }
                Some(_) => {}
            }
        }
        None
    }

    /// Returns why `class` does not satisfy the property `property` of `protocol`: an
    /// attribute satisfies it, of the property's type when the protocol assigns it and of a
    /// type the property's accepts otherwise, and so does a property with a setter where the
    /// protocol has one.
    fn property_unmet(
        &self,
        class: ClassId,
        protocol: ClassId,
        property: &str,
    ) -> Option<(String, bool)> {
        let wanted = &self.classes[protocol.0 as usize];
        let name = &self.classes[class.0 as usize].name;
        let getter = wanted.method(property)?;
        let declared = &self.signatures[getter.0 as usize].returns;
        let settable = wanted.method(&format!("{property}.setter")).is_some();
        let info = &self.classes[class.0 as usize];
        let (found, own_setter) = if let Some(index) = info.attribute(property) {
            let Some(found) = self.attribute_ty(class, index) else {
                return Some((
                    format!("the type of `{name}.{property}` is not known yet"),
                    false,
                ));
            };
            (found, true)
        } else if let Some(owner) = self.property_owner(class, property) {
            let own_getter = self.classes[owner.0 as usize].method(property)?;
            let setter = self.method(class, &format!("{property}.setter")).is_some();
            (
                self.signatures[own_getter.0 as usize].returns.clone(),
                setter,
            )
        } else {
            return Some((
                format!("`{name}` has no attribute or property `{property}`"),
                true,
            ));
        };
        let fits = if settable {
            own_setter && found.matches(declared)
        } else {
            found.is_assignable_to(declared)
        };
        (!fits).then(|| {
            (
                format!(
                    "its `{name}.{property}` is {}, which the protocol's property of type {} \
                     does not take{}",
                    found.with_article(),
                    declared,
                    if settable && !own_setter {
                        ", having no setter"
                    } else {
                        ""
                    }
                ),
                true,
            )
        })
    }

    /// Returns the class from `class` up that defines `name` as a property, if one does.
    pub(super) fn property_owner(&self, class: ClassId, name: &str) -> Option<ClassId> {
        std::iter::successors(Some(class), |each| self.classes[each.0 as usize].base)
            .find(|each| self.classes[each.0 as usize].method(name).is_some())
            .filter(|each| {
                self.classes[each.0 as usize]
                    .properties
                    .iter()
                    .any(|each| each == name)
            })
    }

    /// Returns the class method `name` of `class`: its own copy, which each class has of every
    /// class method it defines or inherits.
    pub(crate) fn class_method_of(
        &self,
        class: ClassId,
        name: &str,
    ) -> Option<crate::typed::FunctionId> {
        own_class_method(&self.classes[class.0 as usize], name)
    }

    /// Returns the type of the class variable `name` that `class` or a base holds, `Error`
    /// while the module that assigns it is not checked; `None` when it holds none.
    pub(crate) fn class_variable_type(&self, class: ClassId, name: &str) -> Option<Type> {
        let holder = std::iter::successors(Some(class), |each| self.classes[each.0 as usize].base)
            .find(|each| {
                self.classes[each.0 as usize]
                    .class_variables
                    .iter()
                    .any(|variable| variable == name)
            })?;
        Some(
            self.holder_symbol(holder, name)
                .map_or(Type::Error, |symbol| {
                    self.symbols[symbol.0 as usize].ty.clone()
                }),
        )
    }
}

/// Returns a static method's signature with a receiver first, so it compares as a method's.
fn with_receiver(signature: &FunctionSignature) -> FunctionSignature {
    let mut parameters = vec![SignatureParameter {
        name: "self".to_owned(),
        ty: Type::Error,
        default: None,
        default_call: None,
        kind: typy_source::syntax::ParameterKind::Normal,
    }];
    parameters.extend(signature.parameters.iter().cloned());
    FunctionSignature {
        parameters,
        returns: signature.returns.clone(),
    }
}

/// Returns the class method `name` a protocol defines.
pub(super) fn own_class_method(
    info: &crate::check::ClassInfo,
    name: &str,
) -> Option<crate::typed::FunctionId> {
    info.class_methods
        .iter()
        .find(|(each, _)| each == name)
        .map(|(_, method)| *method)
}

impl Program {
    /// Returns the read of the class variable `name` of `class`, from the nearest class that
    /// holds one of its own (GEN-17).
    pub(super) fn class_variable_read(
        &mut self,
        class: ClassId,
        name: &str,
        span: typy_diagnostics::Span,
    ) -> Option<crate::typed::TypedExpr> {
        let holder = std::iter::successors(Some(class), |each| self.classes[each.0 as usize].base)
            .find(|each| {
                self.classes[each.0 as usize]
                    .class_variables
                    .iter()
                    .any(|variable| variable == name)
            })?;
        let chain = self.variable_chain(class, holder, name);
        Some(self.chain_read(chain, span))
    }
}
