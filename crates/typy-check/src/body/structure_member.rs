//! Checks what a program does with the members of a structure or union class: reads its class
//! variables and properties, calls its methods, static methods and class methods through an
//! object or the class, makes an object through `__init__`, and calls through `super()` in
//! its methods (FFI-11).

use std::sync::Arc;

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Identifier, Keyword};

use super::BodyChecker;
use crate::ctypes::{CData, MemberKind, StructureClass};
use crate::typed::{
    Argument, AssignTarget, CDataExpr, FunctionId, Passed, SymbolId, TypedExpr, TypedExprKind,
};
use crate::types::Type;

/// Returns the error for a use of a structure's member TyPy plans for 1.0 (FFI-16).
fn planned(span: Span, what: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(201),
        span,
        format!("{what} is planned for TyPy 1.0 (FFI-16)"),
    )
    .with_rule(RuleId::FFI_16)
}

/// Returns `first`, evaluated for its effects, then `then`, which gives the value.
fn sequence(first: TypedExpr, then: TypedExpr) -> TypedExpr {
    let (ty, span) = (then.ty.clone(), then.span);
    TypedExpr {
        kind: TypedExprKind::Sequence {
            first: Box::new(first),
            then: Box::new(then),
        },
        ty,
        span,
    }
}

impl BodyChecker<'_> {
    /// Returns the function a member's hidden name names in the module of `owner`.
    fn structure_function(&self, owner: &StructureClass, hidden: &str) -> Option<FunctionId> {
        if owner.module == self.program.module {
            return self.program.function_ids.get(hidden).copied();
        }
        self.program
            .scopes
            .get(&owner.module)?
            .function_ids
            .get(hidden)
            .copied()
    }

    /// Returns the class variable `name` of `owner`, read from its hidden module variable.
    fn structure_variable(&mut self, owner: &StructureClass, name: &str, span: Span) -> TypedExpr {
        let hidden = StructureClass::member_name(owner.id, name);
        if owner.module == self.program.module {
            self.name(&hidden, span)
        } else {
            self.module_attribute(&owner.module, &hidden, span)
        }
    }

    /// Returns the call of `function` with `first`, when given, then `arguments` bound to its
    /// other parameters.
    fn member_call(
        &mut self,
        (function, first): (FunctionId, Option<TypedExpr>),
        qualified: &str,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> TypedExpr {
        let signature = self.program.signatures[function.0 as usize].clone();
        let mut bound = Vec::new();
        let skip = usize::from(first.is_some());
        if let Some(first) = first {
            let ty = signature
                .parameters
                .first()
                .map(|parameter| parameter.ty.clone());
            bound.push(Argument {
                passed: Passed::Position,
                parameter: 0,
                value: Self::converted(first, ty.as_ref()),
            });
        }
        match self.bind_to(&signature, skip, qualified, arguments, keywords, span) {
            Ok(arguments) => bound.extend(arguments),
            Err(error) => return error,
        }
        Self::typed(
            TypedExprKind::Call {
                function,
                arguments: bound,
                dispatch: false,
            },
            signature.returns,
            span,
        )
    }

    /// Returns the hidden function of the member `name` of kind `kind` defined by `owner`.
    fn member_function(
        &self,
        owner: &StructureClass,
        name: &str,
        setter: bool,
    ) -> Option<FunctionId> {
        let suffix = if setter { "=" } else { "" };
        let hidden = format!("{}{suffix}", StructureClass::member_name(owner.id, name));
        self.structure_function(owner, &hidden)
    }

    /// Checks `object.name` of a structure object, where `name` is no field: a class variable
    /// or a property; `None` when the class has no such member.
    pub(super) fn structure_attribute(
        &mut self,
        object: TypedExpr,
        structure: &Arc<StructureClass>,
        attribute: &Identifier,
        span: Span,
    ) -> Option<TypedExpr> {
        let (owner, member) = structure.member(&attribute.name)?;
        let (owner, kind) = (owner.clone(), member.kind);
        Some(match kind {
            MemberKind::Variable => {
                let read = self.structure_variable(&owner, &attribute.name, span);
                sequence(object, read)
            }
            MemberKind::Property { .. } => {
                let getter = self.member_function(&owner, &attribute.name, false)?;
                let qualified = format!("{}.{}", structure.name, attribute.name);
                self.member_call((getter, Some(object)), &qualified, (&[], &[]), span)
            }
            MemberKind::Method | MemberKind::Static | MemberKind::Class => self.error(
                planned(span, "a method of a structure class held as a value"),
                span,
            ),
        })
    }

    /// Checks `object.name` of a `ctypes` object, and of a structure class whose member `name`
    /// is; gives the object back for any other value.
    pub(super) fn ctypes_attribute(
        &mut self,
        object: TypedExpr,
        attribute: &Identifier,
        span: Span,
    ) -> Result<TypedExpr, TypedExpr> {
        match object.ty.clone() {
            Type::CData(class) => Ok(self.cdata_attribute((object, class), attribute, span)),
            Type::CDataClass(CData::Structure(structure))
                if structure.member(&attribute.name).is_some() =>
            {
                Ok(self
                    .structure_class_attribute(object, &structure, attribute, span)
                    .unwrap_or_else(|| Self::invalid_call(span)))
            }
            // A library reads its name and its C functions (FFI-09).
            Type::ForeignLibrary(_) => Ok(self.library_attribute(object, attribute, span)),
            _ => Err(object),
        }
    }

    /// Checks `Class.name` of a structure class: a class variable; `None` for any other name.
    pub(super) fn structure_class_attribute(
        &mut self,
        class: TypedExpr,
        structure: &Arc<StructureClass>,
        attribute: &Identifier,
        span: Span,
    ) -> Option<TypedExpr> {
        let (owner, member) = structure.member(&attribute.name)?;
        let (owner, kind) = (owner.clone(), member.kind);
        Some(match kind {
            MemberKind::Variable => {
                let read = self.structure_variable(&owner, &attribute.name, span);
                sequence(class, read)
            }
            _ => self.error(
                planned(
                    span,
                    "a method or a property of a structure class held as a value",
                ),
                span,
            ),
        })
    }

    /// Checks `receiver.name(arguments)` where the receiver is a structure object or class and
    /// `name` one of its members; gives the receiver back otherwise.
    pub(super) fn structure_method_call(
        &mut self,
        receiver: TypedExpr,
        name: &Identifier,
        given: (&[Expr], &[Keyword]),
        span: Span,
    ) -> Result<TypedExpr, TypedExpr> {
        let (structure, through_class) = match &receiver.ty {
            Type::CData(CData::Structure(structure)) => (Arc::clone(structure), false),
            Type::CDataClass(CData::Structure(structure)) => (Arc::clone(structure), true),
            _ => return Err(receiver),
        };
        if !through_class && structure.path(&name.name).is_some() {
            return Err(receiver);
        }
        let Some((owner, member)) = structure.member(&name.name) else {
            return Err(receiver);
        };
        let (owner, kind) = (owner.clone(), member.kind);
        let qualified = format!("{}.{}", structure.name, name.name);
        let Some(function) = self.member_function(&owner, &name.name, false) else {
            return Err(receiver);
        };
        Ok(match (kind, through_class) {
            (MemberKind::Method, false) | (MemberKind::Class, true) => {
                self.member_call((function, Some(receiver)), &qualified, given, span)
            }
            // A class method called through an object takes the object's class.
            (MemberKind::Class, false) => {
                let class = Self::typed(
                    TypedExprKind::TypeOf(Box::new(receiver)),
                    Type::CDataClass(CData::Structure(Arc::clone(&structure))),
                    span,
                );
                self.member_call((function, Some(class)), &qualified, given, span)
            }
            (MemberKind::Method | MemberKind::Static, _) => {
                let call = self.member_call((function, None), &qualified, given, span);
                sequence(receiver, call)
            }
            (MemberKind::Variable | MemberKind::Property { .. }, _) => {
                let message = format!(
                    "`{qualified}` is no method, and TyPy calls no other value of a structure class"
                );
                self.error(planned(span, &message), span)
            }
        })
    }

    /// Returns `true` when a class of the program derives from `structure`, so an object made
    /// through a class value is made of the class the value holds.
    fn has_derived(&self, structure: &StructureClass) -> bool {
        self.program
            .foreign
            .structures()
            .iter()
            .any(|each| each.id != structure.id && each.derives_from(structure))
    }

    /// Checks `class(arguments)` of a structure class value: a new object, every byte zero, of
    /// the class the value holds when a class derives from it, then its `__init__` called with
    /// the arguments, or its fields given them.
    pub(super) fn structure_new(
        &mut self,
        class: TypedExpr,
        structure: &Arc<StructureClass>,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> TypedExpr {
        let ty = Type::CData(CData::Structure(Arc::clone(structure)));
        let through_value = self.has_derived(structure);
        let init = structure
            .member("__init__")
            .and_then(|(owner, _)| self.member_function(&owner.clone(), "__init__", false));
        let Some(init) = init else {
            let fields = self.structure_values(structure, arguments, keywords);
            if !through_value {
                return Self::typed(
                    TypedExprKind::CData(CDataExpr::NewStructure(fields)),
                    ty,
                    span,
                );
            }
            return Self::typed(
                TypedExprKind::CData(CDataExpr::NewStructureOf {
                    class: Box::new(class),
                    fields,
                }),
                ty,
                span,
            );
        };
        let zero = if through_value {
            TypedExprKind::CData(CDataExpr::NewStructureOf {
                class: Box::new(class),
                fields: Vec::new(),
            })
        } else {
            TypedExprKind::CData(CDataExpr::NewStructure(Vec::new()))
        };
        let made = self.hidden_variable("made", ty.clone(), span);
        let named = Self::typed(
            TypedExprKind::Named {
                target: made,
                value: Box::new(Self::typed(zero, ty.clone(), span)),
            },
            ty.clone(),
            span,
        );
        let read = || Self::typed(TypedExprKind::Local(made), ty.clone(), span);
        let qualified = format!("{}.__init__", structure.name);
        let call = self.member_call(
            (init, Some(read())),
            &qualified,
            (arguments, keywords),
            span,
        );
        sequence(named, sequence(call, read()))
    }

    /// Checks `super().name(arguments)` in a method of the structure class `owner`, whose
    /// object is the local `object`: the method of the nearest base that defines it, or for
    /// `__init__` without one, the fields given the arguments.
    pub(super) fn structure_super_call(
        &mut self,
        (owner, object): (Arc<StructureClass>, SymbolId),
        name: &Identifier,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> TypedExpr {
        let ty = Type::CData(CData::Structure(Arc::clone(&owner)));
        let read = Self::typed(TypedExprKind::Local(object), ty, span);
        let defined = owner
            .base
            .as_deref()
            .and_then(|base| base.member(&name.name))
            .map(|(holder, member)| (holder.clone(), member.kind));
        match defined {
            Some((holder, MemberKind::Method)) => {
                let Some(function) = self.member_function(&holder, &name.name, false) else {
                    return Self::invalid_call(span);
                };
                let qualified = format!("{}.{}", holder.name, name.name);
                self.member_call(
                    (function, Some(read)),
                    &qualified,
                    (arguments, keywords),
                    span,
                )
            }
            None if name.name == "__init__" => {
                let fields = self.structure_values(&owner, arguments, keywords);
                Self::typed(
                    TypedExprKind::CData(CDataExpr::InitFields {
                        object: Box::new(read),
                        fields,
                    }),
                    Type::NoneType,
                    span,
                )
            }
            _ => {
                for argument in arguments {
                    self.expression(argument);
                }
                self.error(
                    planned(
                        span,
                        &format!("`super().{}` in a method of a structure class", name.name),
                    ),
                    span,
                )
            }
        }
    }

    /// Checks `object.name = value` of a structure object where `name` is no field: a property
    /// with a setter; another attribute is planned, as adding one to an object is (CLS-62).
    pub(super) fn structure_member_target(
        &mut self,
        object: TypedExpr,
        structure: &Arc<StructureClass>,
        attribute: &Identifier,
        ty: &Type,
        span: Span,
    ) -> Option<AssignTarget> {
        let found = structure
            .member(&attribute.name)
            .map(|(owner, member)| (owner.clone(), member.kind));
        let Some((owner, MemberKind::Property { setter: true })) = found else {
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(201),
                    span,
                    format!(
                        "assigning `{}` of a `{}` object, which is no field, is planned for \
                         TyPy 2.0 (CLS-62)",
                        attribute.name, structure.name
                    ),
                )
                .with_rule(RuleId::CLS_62),
            );
            return None;
        };
        let setter = self.member_function(&owner, &attribute.name, true)?;
        let parameters = &self.program.signatures[setter.0 as usize].parameters;
        let (first, value) = (
            parameters.first().map(|parameter| parameter.ty.clone()),
            parameters.get(1).map(|parameter| parameter.ty.clone()),
        );
        if let Some(value) = &value
            && !ty.has_error()
            && !ty.is_assignable_to(value)
        {
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(402),
                    span,
                    format!(
                        "the property `{}.{}` takes {} and is assigned {}",
                        structure.name,
                        attribute.name,
                        value.with_article(),
                        ty.with_article()
                    ),
                )
                .with_rule(RuleId::TYP_03),
            );
            return None;
        }
        Some(AssignTarget::Property {
            object: Box::new(Self::converted(object, first.as_ref())),
            setter,
            value: ty.clone(),
        })
    }

    /// Checks `Class.name = value` of a structure class's variable `name`, where `value` is
    /// of type `ty`: a write of its hidden module variable.
    pub(super) fn structure_class_target(
        &mut self,
        structure: &Arc<StructureClass>,
        attribute: &Identifier,
        ty: &Type,
        span: Span,
    ) -> Option<AssignTarget> {
        let found = structure
            .member(&attribute.name)
            .map(|(owner, member)| (owner.clone(), member.kind));
        let Some((owner, MemberKind::Variable)) = found else {
            self.diagnostics.push(planned(
                span,
                &format!(
                    "assigning `{}` of the structure class `{}`, which is no class variable",
                    attribute.name, structure.name
                ),
            ));
            return None;
        };
        let hidden = StructureClass::member_name(owner.id, &attribute.name);
        let symbol = if owner.module == self.program.module {
            self.program.module_symbols.get(&hidden).copied()
        } else {
            self.program
                .scopes
                .get(&owner.module)
                .and_then(|scope| scope.module_symbols.get(&hidden).copied())
        }?;
        let declared = self.program.symbols[symbol.0 as usize].ty.clone();
        if !ty.has_error() && !ty.is_assignable_to(&declared) {
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(402),
                    span,
                    format!(
                        "`{}.{}` was declared as {declared} and is assigned {}",
                        structure.name,
                        attribute.name,
                        ty.with_article()
                    ),
                )
                .with_rule(RuleId::TYP_03),
            );
            return None;
        }
        Some(AssignTarget::Name(symbol))
    }
}
