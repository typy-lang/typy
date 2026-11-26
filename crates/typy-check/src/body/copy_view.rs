//! Values known only to be some copy of a generic class (GEN-14): `isinstance(x, Box)` and a
//! class pattern `Box(...)` narrow a value to `Box[Any]`, a view of every copy of `Box`. A
//! member not typed by a type parameter keeps its type, and one typed by one is an `Any`
//! value; each read, assignment and call goes through a dispatcher over the copies, written
//! once every copy is known (ADR-0135).

use std::collections::BTreeMap;

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Identifier, Keyword};

use super::{BodyChecker, Program};
use crate::class_type::InstanceClass;
use crate::typed::{
    Argument, AssignTarget, ClassId, EachMember, FunctionId, FunctionSignature, MemberTest,
    SignatureParameter, SymbolId, SymbolKind, TypedExpr, TypedExprKind, TypedFunction, TypedStmt,
};
use crate::types::{Type, TypeObjectOf};

/// What a dispatcher of a copy view does with its member.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ViewUse {
    /// Reads an attribute or a property.
    Read,
    /// Assigns an attribute.
    Store,
    /// Calls a method.
    Call,
}

/// The dispatchers of copy views, by generic class, member and use.
pub(crate) type CopyViews = BTreeMap<(ClassId, String, ViewUse), FunctionId>;

/// Returns the generic class a value of type `ty` is some copy of, when `ty` is a copy view.
pub(crate) fn view_root(ty: &Type) -> Option<ClassId> {
    let (id, generic) = match ty {
        Type::Instance(class) => (class.id, &class.generic),
        Type::Exception(crate::exception::ExceptionClass::Class(class)) => {
            (class.id, &class.generic)
        }
        _ => return None,
    };
    match generic {
        Some((root, arguments))
            if *root == id && arguments.iter().all(|each| *each == Type::Any) =>
        {
            Some(*root)
        }
        _ => None,
    }
}

impl Program {
    /// Returns the view of every copy of the generic class `root`, `root[Any, ...]`.
    pub(crate) fn copy_view(&self, root: ClassId) -> Option<Type> {
        let copies = self.class_copies.borrow();
        let generic = copies.roots.get(&root)?;
        let arguments = vec![Type::Any; generic.parameters.len()];
        // A view of a generic exception class is an exception class (GEN-12).
        if let Some(crate::exception::ExceptionClass::Class(class)) = &generic.exception {
            return Some(Type::Exception(crate::exception::ExceptionClass::copy_of(
                class,
                (root, class.name.clone()),
                (root, arguments),
            )));
        }
        Some(Type::instance(InstanceClass {
            generic: Some((root, arguments)),
            ..generic.instance.clone()
        }))
    }

    /// Returns `ty` with each type parameter of the generic class `root` replaced by `Any`.
    fn viewed(&self, root: ClassId, ty: &Type) -> Type {
        let copies = self.class_copies.borrow();
        let Some(generic) = copies.roots.get(&root) else {
            return ty.clone();
        };
        let Some(owner) = generic.parameters.first().map(|parameter| parameter.owner) else {
            return ty.clone();
        };
        ty.substituted(owner, &vec![Type::Any; generic.parameters.len()])
    }

    /// Returns the dispatcher of `name` used as `used` through a view of `root`, made the
    /// first time; `None` for a member the generic class does not have that way.
    fn view_dispatcher(&mut self, root: ClassId, name: &str, used: ViewUse) -> Option<FunctionId> {
        let key = (root, name.to_owned(), used);
        if let Some(known) = self.copy_views.get(&key) {
            return Some(*known);
        }
        let object = parameter("self", Type::Object);
        // A member a base of the generic class gives is the copies' too.
        let signature =
            match used {
                ViewUse::Read if self.property_owner(root, name).is_some() => {
                    let getter = self.method(root, name)?;
                    FunctionSignature {
                        parameters: vec![object],
                        returns: self.viewed(root, &self.signatures[getter.0 as usize].returns),
                    }
                }
                ViewUse::Read | ViewUse::Store => {
                    let index = self.classes[root.0 as usize].attribute(name)?;
                    let held = self.viewed(root, &self.attribute_ty(root, index)?);
                    if used == ViewUse::Read {
                        FunctionSignature {
                            parameters: vec![object],
                            returns: held,
                        }
                    } else {
                        FunctionSignature {
                            parameters: vec![object, parameter("value", held)],
                            returns: Type::NoneType,
                        }
                    }
                }
                ViewUse::Call => {
                    let method = self.method(root, name)?;
                    let given = self.signatures[method.0 as usize].clone();
                    let mut parameters = vec![object];
                    parameters.extend(given.parameters.iter().skip(1).map(|each| {
                        SignatureParameter {
                            ty: self.viewed(root, &each.ty),
                            ..each.clone()
                        }
                    }));
                    FunctionSignature {
                        parameters,
                        returns: self.viewed(root, &given.returns),
                    }
                }
            };
        let id = self.next_function();
        self.functions.push(None);
        self.signatures.push(signature);
        self.copy_views.insert(key, id);
        Some(id)
    }

    /// Writes the body of every dispatcher of a copy view: a switch over the copies of its
    /// generic class, each arm using the member of the copy the object is an instance of.
    pub(crate) fn write_copy_views(&mut self) {
        let views: Vec<((ClassId, String, ViewUse), FunctionId)> = self
            .copy_views
            .iter()
            .map(|(key, id)| (key.clone(), *id))
            .collect();
        for ((root, name, used), id) in views {
            let function = self.view_body(root, &name, used, id);
            self.functions[id.0 as usize] = Some(function);
        }
    }

    /// Returns the dispatcher `id` of `name` of `root`, with its body.
    fn view_body(
        &mut self,
        root: ClassId,
        name: &str,
        used: ViewUse,
        id: FunctionId,
    ) -> TypedFunction {
        let signature = self.signatures[id.0 as usize].clone();
        let info = &self.classes[root.0 as usize];
        let (class_name, span) = (info.name.clone(), info.span);
        let module = self.class_modules[root.0 as usize].clone();
        let symbols: Vec<SymbolId> = signature
            .parameters
            .iter()
            .map(|each| self.add_symbol(&each.name, SymbolKind::Parameter, each.ty.clone(), span))
            .collect();
        let typed = |kind: TypedExprKind, ty: Type| TypedExpr { kind, ty, span };
        let copies: Vec<ClassId> = self
            .class_copies
            .borrow()
            .copies
            .iter()
            .filter(|copy| copy.root == root && copy.made)
            .filter(|copy| !copy.arguments.iter().any(Type::has_parameter))
            .map(|copy| copy.id)
            .collect();
        let mut arms = Vec::new();
        for copy in copies {
            let Some(arm) = self.view_arm(copy, (name, used), (&signature, &symbols), span) else {
                continue;
            };
            let of = match self.instance_type(copy) {
                Type::Exception(exception) => TypeObjectOf::Exception(exception),
                _ => TypeObjectOf::Instance(copy, self.classes[copy.0 as usize].name.clone()),
            };
            arms.push((MemberTest::Class(of), arm));
        }
        // A view holds an instance of one of the copies, so with none the body never runs.
        let statement = if arms.is_empty() {
            TypedStmt::Raise {
                exception: None,
                cause: crate::typed::RaiseCause::Absent,
                span,
            }
        } else {
            TypedStmt::Return {
                value: Some(typed(
                    TypedExprKind::EachMember(Box::new(EachMember {
                        value: typed(TypedExprKind::Local(symbols[0]), Type::Object),
                        arms,
                        otherwise: None,
                    })),
                    signature.returns.clone(),
                )),
                span,
            }
        };
        TypedFunction {
            id,
            name: name.to_owned(),
            qualified_name: format!("<copies {class_name}.{name}>"),
            module,
            signature,
            parameters: symbols,
            locals: Vec::new(),
            body: vec![statement],
            span,
            generic: false,
            named_targets: Vec::new(),
            generator: None,
        }
    }

    /// Returns the arm of a view's dispatcher for `copy`: its member read, assigned or
    /// called, each value converted to the type the copy takes, an `Any` one through a test,
    /// and the result converted to the dispatcher's.
    fn view_arm(
        &self,
        copy: ClassId,
        (name, used): (&str, ViewUse),
        (signature, symbols): (&FunctionSignature, &[SymbolId]),
        span: Span,
    ) -> Option<TypedExpr> {
        let typed = |kind: TypedExprKind, ty: Type| TypedExpr { kind, ty, span };
        let instance = self.instance_type(copy);
        let object = typed(
            TypedExprKind::Downcast(Box::new(typed(
                TypedExprKind::Local(symbols[0]),
                Type::Object,
            ))),
            instance,
        );
        let given = |position: usize, wanted: &Type| {
            let value = typed(
                TypedExprKind::Local(symbols[position]),
                signature.parameters[position].ty.clone(),
            );
            taken(value, wanted)
        };
        let info = &self.classes[copy.0 as usize];
        let reached = match used {
            ViewUse::Read if self.property_owner(copy, name).is_some() => {
                let getter = self.method(copy, name)?;
                self.view_call(getter, object, Vec::new(), span)
            }
            ViewUse::Read => {
                let index = info.attribute(name)?;
                let ty = self.attribute_ty(copy, index)?;
                typed(
                    TypedExprKind::Attribute {
                        object: Box::new(object),
                        index,
                    },
                    ty,
                )
            }
            ViewUse::Store => {
                let index = info.attribute(name)?;
                let ty = self.attribute_ty(copy, index)?;
                typed(
                    TypedExprKind::Stored {
                        target: Box::new(AssignTarget::Attribute {
                            object: Box::new(object),
                            index,
                        }),
                        value: Box::new(given(1, &ty)),
                    },
                    Type::NoneType,
                )
            }
            ViewUse::Call => {
                let method = self.method(copy, name)?;
                let own = self.signatures[method.0 as usize].clone();
                let values = (1..signature.parameters.len())
                    .map(|position| {
                        let wanted = own
                            .parameters
                            .get(position)
                            .map_or(Type::Error, |each| each.ty.clone());
                        given(position, &wanted)
                    })
                    .collect();
                self.view_call(method, object, values, span)
            }
        };
        Some(BodyChecker::converted(reached, Some(&signature.returns)))
    }

    /// Returns the call of `method` with `object` and `values`, through the method table.
    fn view_call(
        &self,
        method: FunctionId,
        object: TypedExpr,
        values: Vec<TypedExpr>,
        span: Span,
    ) -> TypedExpr {
        let own = &self.signatures[method.0 as usize];
        let mut arguments = vec![Argument {
            passed: crate::typed::Passed::Position,
            parameter: 0,
            value: BodyChecker::converted(object, own.parameters.first().map(|each| &each.ty)),
        }];
        arguments.extend(
            values
                .into_iter()
                .enumerate()
                .map(|(position, value)| Argument {
                    passed: crate::typed::Passed::Position,
                    parameter: position + 1,
                    value,
                }),
        );
        TypedExpr {
            kind: TypedExprKind::Call {
                function: method,
                arguments,
                dispatch: true,
            },
            ty: own.returns.clone(),
            span,
        }
    }
}

/// Returns `value` as `wanted`: an `Any` value through the test of a cast, which raises
/// CPython's `TypeError` for a value of another type, and any other value converted.
fn taken(value: TypedExpr, wanted: &Type) -> TypedExpr {
    if value.ty == Type::Any && !wanted.is_open() {
        return BodyChecker::from_any(value, wanted).unwrap_or_else(|value| value);
    }
    BodyChecker::converted(value, Some(wanted))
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

impl BodyChecker<'_> {
    /// Returns `object.name` read through a view of every copy of `root`.
    pub(super) fn view_read(
        &mut self,
        object: TypedExpr,
        root: ClassId,
        attribute: &Identifier,
        span: Span,
    ) -> TypedExpr {
        let Some(dispatcher) = self
            .program
            .view_dispatcher(root, &attribute.name, ViewUse::Read)
        else {
            if self.program.method(root, &attribute.name).is_some() {
                return self.view_refused(root, attribute, "read as a value", span);
            }
            return self.view_missing(root, attribute, span);
        };
        let returns = self.program.signatures[dispatcher.0 as usize]
            .returns
            .clone();
        Self::typed(
            TypedExprKind::Call {
                function: dispatcher,
                arguments: vec![open_receiver(object)],
                dispatch: false,
            },
            returns,
            span,
        )
    }

    /// Returns the target of `object.name = value` through a view of every copy of `root`.
    pub(super) fn view_target(
        &mut self,
        object: TypedExpr,
        root: ClassId,
        attribute: &Identifier,
        ty: &Type,
        span: Span,
    ) -> Option<AssignTarget> {
        let Some(setter) = self
            .program
            .view_dispatcher(root, &attribute.name, ViewUse::Store)
        else {
            self.view_missing(root, attribute, span);
            return None;
        };
        let held = self.program.signatures[setter.0 as usize].parameters[1]
            .ty
            .clone();
        if !ty.is_assignable_to(&held) {
            let name = self.program.classes[root.0 as usize].name.clone();
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(402),
                    span,
                    format!(
                        "the attribute `{name}.{}` is {held} and is assigned {}",
                        attribute.name,
                        ty.with_article()
                    ),
                )
                .with_rule(RuleId::TYP_03),
            );
            return None;
        }
        Some(AssignTarget::Property {
            object: Box::new(open_receiver(object).value),
            setter,
            value: ty.clone(),
        })
    }

    /// Checks `receiver.name(arguments)` through a view of every copy of `root`.
    pub(super) fn view_call(
        &mut self,
        receiver: TypedExpr,
        root: ClassId,
        name: &Identifier,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> TypedExpr {
        let info = &self.program.classes[root.0 as usize];
        if info.generic_methods.contains(&name.name) || info.static_methods.contains(&name.name) {
            for argument in arguments {
                self.expression(argument);
            }
            return self.view_refused(root, name, "called", span);
        }
        let Some(dispatcher) = self
            .program
            .view_dispatcher(root, &name.name, ViewUse::Call)
        else {
            for argument in arguments {
                self.expression(argument);
            }
            return self.view_missing(root, name, span);
        };
        let signature = self.program.signatures[dispatcher.0 as usize].clone();
        let qualified = format!(
            "{}.{}",
            self.program.classes[root.0 as usize].name, name.name
        );
        let mut bound = vec![open_receiver(receiver)];
        match self.bind_to(&signature, 1, &qualified, arguments, keywords, span) {
            Ok(arguments) => bound.extend(arguments),
            Err(error) => return error,
        }
        Self::typed(
            TypedExprKind::Call {
                function: dispatcher,
                arguments: bound,
                dispatch: false,
            },
            signature.returns,
            span,
        )
    }

    /// Reports a member that no copy of `root` reaches through its view.
    fn view_missing(&mut self, root: ClassId, attribute: &Identifier, span: Span) -> TypedExpr {
        let name = self.program.classes[root.0 as usize].name.clone();
        self.error(
            Diagnostic::new(
                DiagnosticCode::error(414),
                attribute.span,
                format!("`{name}` has no attribute `{}`", attribute.name),
            )
            .with_rule(RuleId::CLS_02),
            span,
        )
    }

    /// Reports a member a view reaches only through the copy it is of, which the program
    /// does not know.
    fn view_refused(
        &mut self,
        root: ClassId,
        attribute: &Identifier,
        how: &str,
        span: Span,
    ) -> TypedExpr {
        let name = self.program.classes[root.0 as usize].name.clone();
        self.error(
            Diagnostic::new(
                DiagnosticCode::error(404),
                attribute.span,
                format!(
                    "`{name}.{}` of a value that is some copy of `{name}` is not {how} in \
                     TyPy, which reaches it only through the copy the value is of",
                    attribute.name
                ),
            )
            .with_rule(RuleId::GEN_14)
            .with_help(format!(
                "call it on a value whose type names the copy, such as `{name}[int]`"
            )),
            span,
        )
    }
}

/// Returns the argument that passes a view's object to a dispatcher, as an `object`.
fn open_receiver(object: TypedExpr) -> Argument {
    Argument {
        passed: crate::typed::Passed::Position,
        parameter: 0,
        value: BodyChecker::converted(object, Some(&Type::Object)),
    }
}
