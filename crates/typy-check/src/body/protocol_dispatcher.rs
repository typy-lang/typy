//! The dispatchers of protocol values (GEN-10, GEN-17, ADR-0041): a function for each member
//! of a protocol, whose body, written once every module is checked, is a switch over the
//! classes that satisfy the protocol, each arm reaching the member of the object's class.

use typy_diagnostics::Span;

use super::{BodyChecker, Program};
use crate::typed::{
    Argument, AssignTarget, ClassId, EachMember, FunctionId, FunctionSignature, MemberTest,
    SignatureParameter, SymbolId, SymbolKind, TypedExpr, TypedExprKind, TypedFunction, TypedStmt,
};
use crate::types::{Type, TypeObjectOf};

/// What a dispatcher reaches through a protocol value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Member {
    /// A method, called with the protocol's method's arguments.
    Method,
    /// An attribute, read.
    Attribute,
    /// An attribute, assigned (GEN-17).
    Setter,
    /// A property, read through an attribute or a property of the class (GEN-17).
    Property,
    /// A property, assigned through an attribute or a property's setter (GEN-17).
    PropertySetter,
    /// A static method, called without the object (GEN-17).
    Static,
    /// A class method, called with the object's class (GEN-17).
    ClassMethod,
    /// A class variable, read (GEN-17).
    ClassVariable,
}

/// The suffix of a setter dispatcher's key, which no Python name holds.
const SETTER: &str = "=";

/// The parts of a dispatcher an arm reads: its signature and its parameters.
type Dispatched<'parts> = (&'parts FunctionSignature, &'parts [SymbolId]);

impl Program {
    /// Makes the dispatcher of each member of the protocol `protocol`, whose bodies are written
    /// once every module is checked; a lookup of a method of the protocol gives its
    /// dispatcher, so every call through a protocol value reaches the object's class.
    pub(crate) fn make_protocol_dispatchers(&mut self, protocol: ClassId) {
        let info = &self.classes[protocol.0 as usize];
        let mut members: Vec<(String, Member)> = info
            .methods
            .iter()
            .map(|(name, _)| {
                let member = if info.properties.contains(name) {
                    Member::Property
                } else if name.ends_with(".setter") {
                    Member::PropertySetter
                } else if info.static_methods.contains(name) {
                    Member::Static
                } else {
                    Member::Method
                };
                (name.clone(), member)
            })
            .collect();
        for attribute in &info.attributes {
            members.push((attribute.name.clone(), Member::Attribute));
            members.push((attribute.name.clone(), Member::Setter));
        }
        members.extend(
            info.class_methods
                .iter()
                .map(|(name, _)| (name.clone(), Member::ClassMethod)),
        );
        members.extend(
            info.class_variable_members
                .iter()
                .map(|(name, _)| (name.clone(), Member::ClassVariable)),
        );
        for (name, member) in members {
            self.protocol_dispatcher(protocol, &name, member);
        }
    }

    /// Returns the dispatcher of the member `name` of the protocol `class`, if it is one.
    pub(crate) fn dispatcher(&self, class: ClassId, name: &str) -> Option<FunctionId> {
        self.protocol_values
            .dispatchers
            .get(&(class, name.to_owned()))
            .copied()
    }

    /// Returns the setter dispatcher of the attribute `name` of the protocol `class`, if it is
    /// one (GEN-17).
    pub(crate) fn setter_dispatcher(&self, class: ClassId, name: &str) -> Option<FunctionId> {
        self.protocol_values
            .dispatchers
            .get(&(class, format!("{name}{SETTER}")))
            .copied()
    }

    /// Returns what the dispatcher `function` reaches, if it is one.
    pub(crate) fn dispatched_member(&self, function: FunctionId) -> Option<Member> {
        self.protocol_values.members.get(&function).copied()
    }

    /// Makes the dispatcher of the member `name` of `protocol`. It takes the protocol value
    /// first and the member's arguments after it: a method's or a property's signature as the
    /// protocol writes it, and for a static or a class method its parameters after the class.
    fn protocol_dispatcher(&mut self, protocol: ClassId, name: &str, member: Member) {
        let instance = self.instance_type(protocol);
        let info = &self.classes[protocol.0 as usize];
        let receiver = parameter("self", instance);
        let mut overloads = None;
        let signature = match member {
            Member::Method | Member::Property | Member::PropertySetter => {
                let method = info.method(name).unwrap_or(FunctionId(0));
                // A call through a protocol value takes the method's overloads (TYP-35).
                overloads = self.overloads.get(&method).cloned();
                self.signatures[method.0 as usize].clone()
            }
            Member::Static | Member::ClassMethod => {
                let method = if member == Member::Static {
                    info.method(name)
                } else {
                    super::protocol_members::own_class_method(info, name)
                };
                let given = &self.signatures[method.unwrap_or(FunctionId(0)).0 as usize];
                let skipped = usize::from(member == Member::ClassMethod);
                let mut parameters = vec![receiver];
                parameters.extend(given.parameters.iter().skip(skipped).cloned());
                FunctionSignature {
                    parameters,
                    returns: given.returns.clone(),
                }
            }
            Member::Attribute | Member::Setter | Member::ClassVariable => {
                let held = if member == Member::ClassVariable {
                    info.class_variable_members
                        .iter()
                        .find(|(each, _)| each == name)
                        .map(|(_, ty)| ty.clone())
                } else {
                    info.attribute(name)
                        .and_then(|index| info.attributes[index].ty.clone())
                }
                .unwrap_or(Type::Error);
                if member == Member::Setter {
                    FunctionSignature {
                        parameters: vec![receiver, parameter("value", held)],
                        returns: Type::NoneType,
                    }
                } else {
                    FunctionSignature {
                        parameters: vec![receiver],
                        returns: held,
                    }
                }
            }
        };
        let id = self.next_function();
        self.functions.push(None);
        self.signatures.push(signature);
        let key = match member {
            Member::Setter => format!("{name}{SETTER}"),
            _ => name.to_owned(),
        };
        self.protocol_values.dispatchers.insert((protocol, key), id);
        self.protocol_values.members.insert(id, member);
        if let Some(overloads) = overloads {
            self.overloads.insert(id, overloads);
        }
    }

    /// Writes the body of every dispatcher: a switch over the classes that satisfy its
    /// protocol, the most derived first, each arm reaching the member of the object's class.
    pub(crate) fn write_protocol_dispatchers(&mut self) {
        let dispatchers: Vec<((ClassId, String), FunctionId)> = self
            .protocol_values
            .dispatchers
            .iter()
            .map(|(key, id)| (key.clone(), *id))
            .collect();
        for ((protocol, key), id) in dispatchers {
            let member = self.dispatched_member(id).unwrap_or(Member::Method);
            let name = key.strip_suffix(SETTER).unwrap_or(&key).to_owned();
            let function = self.dispatcher_body(protocol, &name, member, id);
            self.functions[id.0 as usize] = Some(function);
        }
    }

    /// Returns the dispatcher `id` of the member `name` of `protocol`, with its body.
    fn dispatcher_body(
        &mut self,
        protocol: ClassId,
        name: &str,
        member: Member,
        id: FunctionId,
    ) -> TypedFunction {
        let signature = self.signatures[id.0 as usize].clone();
        let info = &self.classes[protocol.0 as usize];
        let (protocol_name, span) = (info.name.clone(), info.span);
        let module = self.class_modules[protocol.0 as usize].clone();
        let symbols: Vec<SymbolId> = signature
            .parameters
            .iter()
            .map(|parameter| {
                self.add_symbol(
                    &parameter.name,
                    SymbolKind::Parameter,
                    parameter.ty.clone(),
                    span,
                )
            })
            .collect();
        let typed = |kind: TypedExprKind, ty: Type| TypedExpr { kind, ty, span };
        let receiver = typed(
            TypedExprKind::Local(symbols[0]),
            signature.parameters[0].ty.clone(),
        );
        let mut arms = Vec::new();
        for class in self.satisfying_classes(protocol) {
            let reached = (protocol, name, member);
            let Some(arm) = self.dispatcher_arm(class, reached, (&signature, &symbols), span)
            else {
                continue;
            };
            let of = TypeObjectOf::Instance(class, self.classes[class.0 as usize].name.clone());
            arms.push((MemberTest::Class(of), arm));
        }
        // No value of the protocol is made when no class satisfies it, so the body never runs.
        let builtin = self
            .protocol_values
            .builtin_arms
            .contains_key(&(protocol, name.to_owned()));
        let statement = if arms.is_empty() && !builtin {
            TypedStmt::Raise {
                exception: None,
                cause: crate::typed::RaiseCause::Absent,
                span,
            }
        } else {
            // A built-in value the protocol holds reaches its member through the `Any`
            // machinery, after every class's arm is tested (GEN-17).
            let otherwise = self
                .protocol_values
                .builtin_arms
                .get(&(protocol, name.to_owned()))
                .map(|arm| {
                    let open = BodyChecker::converted(receiver.clone(), Some(&Type::Any));
                    let call = self.arm_call(*arm, Some(open), (&signature, &symbols), span);
                    Box::new(BodyChecker::converted(call, Some(&signature.returns)))
                });
            TypedStmt::Return {
                value: Some(typed(
                    TypedExprKind::EachMember(Box::new(EachMember {
                        value: receiver,
                        arms,
                        otherwise,
                    })),
                    signature.returns.clone(),
                )),
                span,
            }
        };
        TypedFunction {
            id,
            name: name.to_owned(),
            qualified_name: format!("<protocol {protocol_name}.{name}>"),
            module,
            signature,
            parameters: symbols,
            locals: Vec::new(),
            body: vec![statement],
            span,
            // A generic protocol's own dispatcher is checked, never run: each copy of the
            // protocol has its own (GEN-13).
            generic: self.class_copies.borrow().roots.contains_key(&protocol)
                || self
                    .class_copies
                    .borrow()
                    .copy(protocol)
                    .is_some_and(|copy| copy.arguments.iter().any(Type::has_parameter)),
            named_targets: Vec::new(),
            generator: None,
        }
    }

    /// Returns the classes that satisfy `protocol`, each class derived from another before it.
    pub(super) fn satisfying_classes(&self, protocol: ClassId) -> Vec<ClassId> {
        let mut classes: Vec<ClassId> = self
            .protocol_values
            .fits
            .iter()
            .filter(|(_, each)| *each == protocol)
            .map(|(class, _)| *class)
            .collect();
        let depth = |class: ClassId| {
            std::iter::successors(Some(class), |each| self.classes[each.0 as usize].base).count()
        };
        classes.sort_by_key(|class| std::cmp::Reverse(depth(*class)));
        classes
    }

    /// Returns the arm of a dispatcher for `class`: the member of the class it reaches, with
    /// the dispatcher's arguments each converted to the type the member takes and the result
    /// converted to the dispatcher's.
    fn dispatcher_arm(
        &mut self,
        class: ClassId,
        (protocol, name, member): (ClassId, &str, Member),
        (signature, symbols): Dispatched<'_>,
        span: Span,
    ) -> Option<TypedExpr> {
        let typed = |kind: TypedExprKind, ty: Type| TypedExpr { kind, ty, span };
        let instance = self.instance_type(class);
        let object = typed(
            TypedExprKind::Downcast(Box::new(typed(
                TypedExprKind::Local(symbols[0]),
                signature.parameters[0].ty.clone(),
            ))),
            instance,
        );
        let value = |position: usize| {
            typed(
                TypedExprKind::Local(symbols[position]),
                signature.parameters[position].ty.clone(),
            )
        };
        // A property's setter is held as `name.setter`, beside its getter.
        let attribute =
            self.classes[class.0 as usize].attribute(name.strip_suffix(".setter").unwrap_or(name));
        let reached = match member {
            Member::Method => {
                let method = self.method(class, name)?;
                let method = self
                    .protocol_values
                    .arm_methods
                    .get(&(class, protocol, name.to_owned()))
                    .copied()
                    .unwrap_or(method);
                self.arm_call(method, Some(object), (signature, symbols), span)
            }
            Member::Attribute | Member::Property if attribute.is_some() => {
                let index = attribute?;
                let ty = self.attribute_ty(class, index)?;
                typed(
                    TypedExprKind::Attribute {
                        object: Box::new(object),
                        index,
                    },
                    ty,
                )
            }
            Member::Setter | Member::PropertySetter if attribute.is_some() => {
                let index = attribute?;
                let ty = self.attribute_ty(class, index)?;
                typed(
                    TypedExprKind::Stored {
                        target: Box::new(AssignTarget::Attribute {
                            object: Box::new(object),
                            index,
                        }),
                        value: Box::new(BodyChecker::converted(value(1), Some(&ty))),
                    },
                    Type::NoneType,
                )
            }
            Member::Attribute | Member::Setter => return None,
            Member::Property | Member::PropertySetter => {
                let method = self.method(class, name)?;
                self.arm_call(method, Some(object), (signature, symbols), span)
            }
            Member::Static => {
                let method = self.method(class, name)?;
                self.arm_call(method, None, (signature, symbols), span)
            }
            Member::ClassMethod => {
                let method = self.class_method_of(class, name)?;
                let of = TypeObjectOf::Instance(class, self.classes[class.0 as usize].name.clone());
                let class_object = typed(
                    TypedExprKind::TypeObject(Box::new(of.clone())),
                    TypeObjectOf::type_of(Some(of)),
                );
                self.arm_call(method, Some(class_object), (signature, symbols), span)
            }
            Member::ClassVariable => self.class_variable_read(class, name, span)?,
        };
        // A member whose result is `Self` gives the class's instance as a protocol value
        // (TYP-36).
        Some(BodyChecker::converted(
            reached,
            Some(&signature.returns.with_self(None)),
        ))
    }

    /// Returns the call of `method` with `first`, the object or the class it takes first, or
    /// with nothing for a static method, then the dispatcher's arguments after the protocol
    /// value, each converted to the parameter that takes it.
    fn arm_call(
        &self,
        method: FunctionId,
        first: Option<TypedExpr>,
        (signature, symbols): Dispatched<'_>,
        span: Span,
    ) -> TypedExpr {
        let typed = |kind: TypedExprKind, ty: Type| TypedExpr { kind, ty, span };
        let own = &self.signatures[method.0 as usize];
        let mut arguments = Vec::new();
        if let Some(first) = first {
            arguments.push(Argument {
                passed: crate::typed::Passed::Position,
                parameter: 0,
                value: BodyChecker::converted(first, own.parameters.first().map(|each| &each.ty)),
            });
        }
        let offset = arguments.len();
        for (position, (parameter, symbol)) in
            signature.parameters.iter().zip(symbols).enumerate().skip(1)
        {
            let value = typed(TypedExprKind::Local(*symbol), parameter.ty.with_self(None));
            let at = position - 1 + offset;
            let wanted = own.parameters.get(at).map(|each| each.ty.with_self(None));
            // A protocol value where the class's method takes `Self` is tested to be of the
            // class, as any value of the protocol may be given (TYP-36, ADR-0158).
            let value = match &wanted {
                Some(class @ Type::Instance(_)) if parameter.ty.is_plain_self() => {
                    let kept = value.clone();
                    BodyChecker::tested_as(value, class, span).unwrap_or(kept)
                }
                _ => BodyChecker::converted(value, wanted.as_ref()),
            };
            arguments.push(Argument {
                passed: crate::typed::Passed::Position,
                parameter: at,
                value,
            });
        }
        typed(
            TypedExprKind::Call {
                function: method,
                arguments,
                dispatch: true,
            },
            // A result of `Self` is an instance of the class (TYP-36).
            own.returns.with_self(None),
        )
    }
}

/// Returns a parameter `name` of type `ty` passed by position or by keyword.
fn parameter(name: &str, ty: Type) -> SignatureParameter {
    SignatureParameter {
        name: name.to_owned(),
        ty,
        default: None,
        default_call: None,
        kind: typy_source::syntax::ParameterKind::Normal,
    }
}
