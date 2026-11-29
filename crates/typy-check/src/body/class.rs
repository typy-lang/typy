//! Checks what a body does with classes: makes instances, reads and assigns their attributes,
//! and calls their methods (CLS-01, CLS-02). Inside `__init__`, the instance is used only to
//! assign and read attributes until every attribute is assigned, so no attribute is ever read
//! before it holds a value.

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Identifier, Keyword};

use super::BodyChecker;
use super::builtin_module::is_builtin_module;
use super::flow::Fact;
use crate::exception::ExceptionClass;
use crate::typed::{Argument, AssignTarget, ClassId, InitCall, SymbolId, TypedExpr, TypedExprKind};
use crate::types::Type;

/// The `__init__` being checked: its class, and the parameter that holds the new instance.
#[derive(Clone, Copy, Debug)]
pub(super) struct Initializing {
    pub(super) class: ClassId,
    pub(super) instance: SymbolId,
}

impl BodyChecker<'_> {
    /// Returns the instance an attribute expression names when it is the instance `__init__`
    /// is building, read without the check that it is complete.
    fn initialized_instance(&self, value: &Expr) -> Option<(Initializing, Span)> {
        let initializing = self.initializing?;
        let Expr::Name { id, span } = value else {
            return None;
        };
        (self.locals.get(id) == Some(&initializing.instance)).then_some((initializing, *span))
    }

    /// Returns true when every attribute of the class `__init__` builds is assigned here.
    pub(super) fn instance_is_complete(&self, initializing: Initializing) -> bool {
        let count = self.program.classes[initializing.class.0 as usize]
            .attributes
            .len();
        self.assigned
            .as_ref()
            .is_none_or(|facts| (0..count).all(|index| facts.contains(&Fact::Attribute(index))))
    }

    /// Reports a use of the instance `__init__` builds before every attribute is assigned, or,
    /// when `ending`, a way out of `__init__` that leaves one unassigned.
    pub(super) fn incomplete_instance(
        &mut self,
        initializing: Initializing,
        span: Span,
        ending: bool,
    ) {
        let class = &self.program.classes[initializing.class.0 as usize];
        let missing: Vec<String> = class
            .attributes
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                self.assigned
                    .as_ref()
                    .is_some_and(|facts| !facts.contains(&Fact::Attribute(*index)))
            })
            .map(|(_, attribute)| format!("`{}`", attribute.name))
            .collect();
        let message = if ending {
            format!(
                "`__init__` can end without assigning {}",
                missing.join(", ")
            )
        } else {
            format!(
                "the instance is used before `__init__` assigns {}",
                missing.join(", ")
            )
        };
        self.diagnostics.push(
            Diagnostic::new(DiagnosticCode::error(309), span, message)
                .with_rule(RuleId::CLS_01)
                .with_help("assign every attribute first"),
        );
    }

    /// Checks the value an attribute expression reads or assigns; the instance `__init__` is
    /// building is read without the check that it is complete.
    fn instance_object(&mut self, value: &Expr) -> TypedExpr {
        if let Some((initializing, span)) = self.initialized_instance(value) {
            return Self::typed(
                TypedExprKind::Local(initializing.instance),
                self.program.instance_type(initializing.class),
                span,
            );
        }
        let object = self.expression(value);
        self.through_union_base(object)
    }

    /// Returns the checked object an attribute is read from, or the read itself of an
    /// attribute of a module, or of an `Any` object, which is bound to the object's type
    /// (TYP-25, ADR-0125).
    fn attribute_object(
        &mut self,
        value: &Expr,
        attribute: &Identifier,
        span: Span,
    ) -> Result<TypedExpr, TypedExpr> {
        if let Some(read) = self.attribute_of_module(value, attribute, span) {
            return Err(read);
        }
        if let Some(refused) = self.declaration_read(value, attribute, span) {
            return Err(refused);
        }
        if let Some(refused) = self.name_not_given(value, attribute) {
            return Err(self.error(refused, span));
        }
        let object = self.instance_object(value);
        // A narrowed attribute read from a path a call reset raises CPython's error (TYP-38).
        let object = Self::checked_for_attribute(object, &attribute.name);
        if object.ty == Type::Any {
            return Err(self.any_attribute(object, attribute, span));
        }
        Ok(object)
    }

    /// Returns the error for `module.name` of `typing`, `collections.abc`, `types`,
    /// `dataclasses`, `abc` or `enum` where TyPy gives no such name, as `from module import
    /// name` reports it, since such a module is read only through the names it gives.
    pub(super) fn name_not_given(
        &self,
        value: &Expr,
        attribute: &Identifier,
    ) -> Option<Diagnostic> {
        // `collections.abc.name` reads the module `collections.abc` through `collections`.
        let (id, submodule) = match value {
            Expr::Name { id, .. } => (id, None),
            Expr::Attribute {
                value: inner,
                attribute: submodule,
                ..
            } => match inner.as_ref() {
                Expr::Name { id, .. } => (id, Some(&submodule.name)),
                _ => return None,
            },
            _ => return None,
        };
        if self.locals.contains_key(id) {
            return None;
        }
        let bound = self.program.annotation_modules.get(id)?;
        let module = submodule.map_or_else(|| bound.clone(), |name| format!("{bound}.{name}"));
        if !crate::check::ANNOTATION_MODULES.contains(&module.as_str())
            || crate::check::annotation_name(&module, &attribute.name).is_some()
        {
            return None;
        }
        Some(super::import::not_given(&module, attribute))
    }

    /// Returns `object.name` read through a dispatcher: of a protocol value, the member of the
    /// object's class (ADR-0041), and of some copy of a generic class, the member of the copy
    /// it is of (GEN-14); gives back the object for any other value.
    fn dispatched_read(
        &mut self,
        object: TypedExpr,
        attribute: &Identifier,
        span: Span,
    ) -> Result<TypedExpr, TypedExpr> {
        if let Some(root) = super::copy_view::view_root(&object.ty) {
            return Ok(self.view_read(object, root, attribute, span));
        }
        match object.ty.class_id() {
            Some(class) if self.program.is_protocol(class) => {
                Ok(self.protocol_attribute(object, class, attribute, span))
            }
            _ => Err(object),
        }
    }

    /// Returns the target of `object.name = value` through a dispatcher, as `dispatched_read`
    /// reads one; gives back the object for any other value.
    fn dispatched_target(
        &mut self,
        object: TypedExpr,
        attribute: &Identifier,
        ty: &Type,
        span: Span,
    ) -> Result<Option<AssignTarget>, TypedExpr> {
        if let Some(root) = super::copy_view::view_root(&object.ty) {
            return Ok(self.view_target(object, root, attribute, ty, span));
        }
        match object.ty.class_id() {
            Some(class) if self.program.is_protocol(class) => {
                Ok(self.protocol_attribute_target((object, class), attribute, ty, span))
            }
            _ => Err(object),
        }
    }

    /// Returns the error for an attribute of a module read other than through a name that
    /// binds it, such as through a class variable, which MOD-19 plans.
    pub(super) fn held_module(span: Span) -> Diagnostic {
        Diagnostic::new(
            DiagnosticCode::error(201),
            span,
            "the attributes of a module held other than by a name are planned for TyPy 1.0 \
             (MOD-19)",
        )
        .with_rule(RuleId::MOD_19)
    }

    /// Returns an instance with its class, after reporting a value that is not an instance.
    fn as_instance(&mut self, object: TypedExpr) -> Option<(TypedExpr, ClassId)> {
        match &object.ty {
            _ if let Some(class) = object.ty.class_id() => Some((object, class)),
            Type::Error => None,
            Type::Module(_) => {
                self.diagnostics.push(Self::held_module(object.span));
                None
            }
            other => {
                let message = format!("{} has no attributes in TyPy", other.with_article());
                let mut diagnostic =
                    Diagnostic::new(DiagnosticCode::error(412), object.span, message)
                        .with_rule(RuleId::LIB_03);
                if let Some(help) = super::operator::open_help(other) {
                    diagnostic = diagnostic.with_help(help);
                }
                self.diagnostics.push(diagnostic);
                None
            }
        }
    }

    /// Returns the position of an attribute of a class, after reporting a name the class
    /// does not have, or names as a method, which an assignment does not replace, since TyPy
    /// does not change a class's attributes when the program runs (STD-04).
    fn attribute_index(&mut self, class: ClassId, attribute: &Identifier) -> Option<usize> {
        let info = &self.program.classes[class.0 as usize];
        if let Some(index) = info.attribute(&attribute.name) {
            return Some(index);
        }
        let message = if self.has_method(class, &attribute.name) {
            format!(
                "`{}.{}` is a method, which an assignment does not replace",
                info.name, attribute.name
            )
        } else {
            format!(
                "`{}` has no attribute `{}`",
                info.shown_name(),
                attribute.name
            )
        };
        self.diagnostics.push(
            Diagnostic::new(DiagnosticCode::error(414), attribute.span, message)
                .with_rule(RuleId::CLS_02),
        );
        None
    }

    /// Returns `value.attribute` when `value` names a module: a name of a built-in module, or
    /// a variable of a module of the program.
    fn attribute_of_module(
        &mut self,
        value: &Expr,
        attribute: &Identifier,
        span: Span,
    ) -> Option<TypedExpr> {
        let module = self.module_of(value)?;
        if is_builtin_module(&module) {
            return Some(self.builtin_attribute(&module, attribute, span));
        }
        let read = self.module_attribute(&module, &attribute.name, span);
        Some(self.through_lazy_module(value, read))
    }

    /// Checks `value.attribute`, read as a value.
    pub(super) fn attribute(
        &mut self,
        value: &Expr,
        attribute: &Identifier,
        span: Span,
    ) -> TypedExpr {
        let object = match self.attribute_object(value, attribute, span) {
            Ok(object) => object,
            Err(read) => return read,
        };
        if let Some(refused) = self.refused_member(&object, attribute) {
            return refused;
        }
        if let Some(added) = self.added_member_of(&object.ty, &attribute.name, attribute.span) {
            return self.error(added, span);
        }
        let object = match self.ctypes_attribute(object, attribute, span) {
            Ok(read) => return read,
            Err(object) => object,
        };
        if let Type::TypeObject(Some(of)) = &object.ty
            && let Some(class) = Self::program_class(of)
            && let Some(read) = self.class_value_read(class, attribute, span)
        {
            return read;
        }
        if let Type::TypeObject(Some(of)) = &object.ty
            && let Some(class) = Self::program_class(of)
            && self.has_method(class, &attribute.name)
        {
            return self.class_method_value(object, class, attribute, span);
        }
        // A `ctypes` class is a type object too, whose `__name__` its type object holds
        // (FFI-10).
        if let Type::TypeObject(_)
        | Type::CDataClass(_)
        | Type::CtypesFunction(crate::ctypes::CtypesFunction::Library) = object.ty
        {
            return self.type_object_attribute(object, attribute, span);
        }
        if matches!(object.ty, Type::TypeAlias(_)) {
            return self.type_alias_attribute(object, attribute, span);
        }
        if object.ty == Type::VersionInfo {
            return self.version_info_attribute(object, attribute, span);
        }
        if matches!(object.ty, Type::Slice | Type::Range) {
            return self.slice_attribute(object, attribute, span);
        }
        if object.ty.is_file() {
            return self.file_attribute(object, attribute, span);
        }
        if let Some(field) = self.os_error_field(&object, attribute, span) {
            return field;
        }
        // A method of a built-in value is a value where a `Callable` is expected (FUN-08).
        if object.ty.class_id().is_none()
            && crate::method::Method::of(&object.ty, &attribute.name).is_some()
        {
            return self.bound_builtin_method(object, attribute, span);
        }
        let object = match self.dispatched_read(object, attribute, span) {
            Ok(read) => return read,
            Err(object) => object,
        };
        let Some((object, class)) = self.as_instance(object) else {
            return Self::invalid_call(span);
        };
        if let Some(getter) = self.property_getter(class, &attribute.name) {
            return self.property_read(object, getter, span);
        }
        // A class variable is read through an instance; reading it does not evaluate the
        // instance again, which is a variable or an attribute, so it has no effect. One a
        // subclass may hold of its own is read through the instance's class (ADR-0037).
        if self.program.classes[class.0 as usize]
            .attribute(&attribute.name)
            .is_none()
        {
            if let Some(read) = self.shared_class_variable(&object, class, attribute, span) {
                return read;
            }
            if let Some(read) = self.class_value_read(class, attribute, span) {
                return read;
            }
            if self.has_method(class, &attribute.name) {
                return self.instance_method_value(object, class, attribute, span);
            }
        }
        let Some(index) = self.attribute_index(class, attribute) else {
            return Self::invalid_call(span);
        };
        if self.initialized_instance(value).is_some()
            && self
                .assigned
                .as_ref()
                .is_some_and(|facts| !facts.contains(&Fact::Attribute(index)))
        {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(309),
                    span,
                    format!("`{}` is read before `__init__` assigns it", attribute.name),
                )
                .with_rule(RuleId::CLS_01),
                span,
            );
        }
        let Some(ty) = self.program.attribute_ty(class, index) else {
            return self.type_not_known_yet(class, attribute, span);
        };
        self.attribute_read(object, (index, ty), &attribute.name, span)
    }

    /// Returns the read of the attribute at `index`, declared `ty`, of `object`: as its
    /// narrowed type where a test or an assignment narrowed it (TYP-38), and as the class it
    /// is read through where it is declared `Self` (TYP-36).
    fn attribute_read(
        &mut self,
        object: TypedExpr,
        (index, ty): (usize, Type),
        name: &str,
        span: Span,
    ) -> TypedExpr {
        let receiver = object.ty.clone();
        let read = Self::typed(
            TypedExprKind::Attribute {
                object: Box::new(object),
                index,
            },
            ty.clone(),
            span,
        );
        let read = self.narrowed_attribute(read, name);
        Self::read_through(read, &ty, &receiver)
    }

    /// Returns E0310 for an attribute whose type the `__init__` that assigns it gives, which
    /// is checked after this code.
    pub(super) fn type_not_known_yet(
        &mut self,
        class: ClassId,
        attribute: &Identifier,
        span: Span,
    ) -> TypedExpr {
        let info = &self.program.classes[class.0 as usize];
        let message = format!(
            "the type of `{}.{}` is not known here, because `{}.__init__` gives it and is \
             checked later",
            info.name, attribute.name, info.name
        );
        let help = format!(
            "declare it in the class body, such as `{}: int`",
            attribute.name
        );
        self.error(
            Diagnostic::new(DiagnosticCode::error(310), attribute.span, message)
                .with_rule(RuleId::CLS_01)
                .with_help(help),
            span,
        )
    }

    /// Returns the type an attribute target already has, which a value without a type of its
    /// own, such as `[]`, takes.
    pub(super) fn attribute_type(&self, value: &Expr, attribute: &Identifier) -> Option<Type> {
        // The object may itself be an attribute, as in `tree.left.right = node`.
        let class = match self.initialized_instance(value) {
            Some((initializing, _)) => initializing.class,
            None => self.peek_type(value)?.without_none().class_id()?,
        };
        let index = self.program.classes[class.0 as usize].attribute(&attribute.name)?;
        let ty = self.program.attribute_ty(class, index)?;
        // An attribute declared with `Self` takes, written through other than `self`, values
        // of the class it is written through (TYP-36, ADR-0158).
        if ty.has_self()
            && !self.names_self(value)
            && let Some(receiver) = self.peek_type(value)
        {
            return Some(ty.with_self(Some(&receiver.without_none())));
        }
        Some(ty)
    }

    /// Returns the class that declares the attribute at `index` of `class`, with the attribute's
    /// type once it is known. An inherited attribute takes its type from the class that declares
    /// it; a copy of a generic class made before the generic class's `__init__` was checked
    /// takes it from the generic class's, and keeps it (ADR-0028).
    fn known_attribute(&mut self, class: ClassId, index: usize) -> (ClassId, Option<Type>) {
        let owner = self.program.declaring(class, index);
        let known = self.program.attribute_ty(owner, index);
        if let Some(known) = &known {
            self.program.classes[owner.0 as usize].attributes[index]
                .ty
                .get_or_insert_with(|| known.clone());
        }
        (owner, known)
    }

    /// Checks `value.attribute = ...` with a value of type `ty`, or with the annotation
    /// `declared`: the value of a `ctypes` object (FFI-03), or an attribute of an instance.
    pub(super) fn attribute_target(
        &mut self,
        value: &Expr,
        attribute: &Identifier,
        ty: &Type,
        declared: Option<Type>,
        span: Span,
    ) -> Option<AssignTarget> {
        if self.declaration_target(value, attribute) {
            return None;
        }
        let object = self.instance_object(value);
        // Assigning through a narrowed path a call reset raises CPython's error (TYP-38).
        let object = Self::checked_for_attribute(object, &attribute.name);
        if let Type::CData(class) = object.ty.clone() {
            return self.cdata_attribute_target((object, class), attribute, ty, span);
        }
        // A structure class's variable is written through the class (FFI-11).
        if let Type::CDataClass(crate::ctypes::CData::Structure(structure)) = object.ty.clone() {
            return self.structure_class_target(&structure, attribute, ty, span);
        }
        let object = match self.dispatched_target(object, attribute, ty, span) {
            Ok(target) => return target,
            Err(object) => object,
        };
        self.instance_attribute_target((object, value), attribute, ty, declared, span)
    }

    /// Checks `value.attribute = ...` of an instance, `object` being `value` checked. In
    /// `__init__` the first assignment of an attribute the class body does not declare gives
    /// it its type; anywhere else only an attribute of the class is assigned (CLS-02).
    fn instance_attribute_target(
        &mut self,
        (object, value): (TypedExpr, &Expr),
        attribute: &Identifier,
        ty: &Type,
        declared: Option<Type>,
        span: Span,
    ) -> Option<AssignTarget> {
        let (object, class) = self.as_instance(object)?;
        if self.class_variable_through_instance(class, attribute, span) {
            return None;
        }
        if let Some(getter) = self.property_getter(class, &attribute.name) {
            return self.property_target((&object, class, getter), attribute, ty, span);
        }
        let index = self.attribute_index(class, attribute)?;
        let initializing = self.initialized_instance(value).is_some();
        // The attribute counts as assigned even when the value is wrong, so one cause gives
        // one error.
        if initializing && let Some(facts) = &mut self.assigned {
            facts.insert(Fact::Attribute(index));
        }
        if self.refuse_frozen_field(class, attribute, value, span)
            || self.refuse_final_attribute(class, index, span)
        {
            return None;
        }
        let (owner, known) = self.known_attribute(class, index);
        let info = &mut self.program.classes[owner.0 as usize];
        let attribute_type = match (&known, declared) {
            (None, Some(declared)) if initializing => {
                info.attributes[index].ty = Some(declared.clone());
                declared
            }
            (None, None) if initializing => {
                if matches!(ty, Type::NoneType) {
                    let message = format!(
                        "`{}` is first assigned `None`, which does not give it a type",
                        attribute.name
                    );
                    let help = format!(
                        "annotate it, such as `self.{}: int | None = None`",
                        attribute.name
                    );
                    self.diagnostics.push(
                        Diagnostic::new(DiagnosticCode::error(410), span, message)
                            .with_rule(RuleId::TYP_05)
                            .with_help(help),
                    );
                    return None;
                }
                info.attributes[index].ty = Some(ty.clone());
                ty.clone()
            }
            (Some(existing), declared) => {
                let existing = existing.clone();
                if let Some(declared) = declared
                    && !declared.matches(&existing)
                {
                    self.diagnostics.push(
                        Diagnostic::new(
                            DiagnosticCode::error(402),
                            span,
                            format!(
                                "`{}` is {} and is declared again as {declared}",
                                attribute.name,
                                existing.with_article()
                            ),
                        )
                        .with_rule(RuleId::TYP_03),
                    );
                }
                existing
            }
            (None, _) => {
                let message = format!(
                    "the type of `{}.{}` is not known here, because `{}.__init__` gives it and \
                     is checked later",
                    info.name, attribute.name, info.name
                );
                self.diagnostics.push(
                    Diagnostic::new(DiagnosticCode::error(310), attribute.span, message)
                        .with_rule(RuleId::CLS_01),
                );
                return None;
            }
        };
        let attribute_type = self.written_type(attribute_type, value, &object.ty);
        if !ty.is_assignable_to(&attribute_type) {
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(402),
                    span,
                    format!(
                        "`{}` is {} and is assigned {}",
                        attribute.name,
                        attribute_type.with_article(),
                        ty.with_article()
                    ),
                )
                .with_rule(RuleId::TYP_03),
            );
        }
        self.attribute_assigned(&object, (class, index));
        Some(AssignTarget::Attribute {
            object: Box::new(object),
            index,
        })
    }

    /// Returns the error for making an instance of a class whose attributes the `__init__`
    /// that runs, its own or its nearest base's, does not all assign: one the class body
    /// declares without an `__init__` of the class, which CPython reports as missing when it
    /// is read (CLS-01).
    fn unassigned_on_creation(&self, class: ClassId, span: Span) -> Option<Diagnostic> {
        let info = &self.program.classes[class.0 as usize];
        let mut current = Some(class);
        let mut assigned = 0;
        while let Some(each) = current {
            let other = &self.program.classes[each.0 as usize];
            if other.init.is_some() {
                assigned = other.attributes.len();
                break;
            }
            current = other.base;
        }
        let defaults = self.defaults(class);
        let missing: Vec<String> = info
            .attributes
            .iter()
            .enumerate()
            .skip(assigned)
            .filter(|(index, _)| !defaults.contains(index))
            .map(|(_, attribute)| format!("`{}`", attribute.name))
            .collect();
        if missing.is_empty() {
            return None;
        }
        Some(
            Diagnostic::new(
                DiagnosticCode::error(309),
                span,
                format!(
                    "an instance of `{}` would hold {} without a value, since no `__init__` \
                     that runs assigns it",
                    info.name,
                    missing.join(", ")
                ),
            )
            .with_rule(RuleId::CLS_01)
            .with_help(format!(
                "define `__init__` in `{}` and assign it there",
                info.name
            )),
        )
    }

    /// Checks `Class(arguments)` of a class the call names: a protocol, and a class with
    /// abstract methods without an override, have no instances (GEN-04, CLS-45).
    pub(super) fn new_instance(
        &mut self,
        class: ClassId,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        if let Some(refused) = self.protocol_called(class, arguments, span) {
            return refused;
        }
        if let Some(refused) = self.abstract_called(class, arguments, span) {
            return refused;
        }
        // Calling an enum class finds a member by its value (CLS-44).
        if let Some(found) = self.enum_lookup(class, arguments, keywords, span) {
            return found;
        }
        // `frozendict` takes what `dict` takes (DAT-18).
        if let Some(made) = self.frozendict_made(class, arguments, keywords, span) {
            return made;
        }
        // A `TypedDict` class makes a dict of the keys it names (TYP-32).
        if let Some(made) = self.typed_dict_made(class, arguments, keywords, span) {
            return made;
        }
        self.instance_made(class, arguments, keywords, span)
    }

    /// Checks `Class(arguments)`: the arguments of `__init__`, without the instance, or none
    /// for a class without `__init__`. An exception class without `__init__` takes positional
    /// arguments of any type, as its built-in base does.
    pub(super) fn instance_made(
        &mut self,
        class: ClassId,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let class = match self.class_to_call(class, arguments, keywords, span) {
            Ok(class) => class,
            Err(error) => return error,
        };
        let name = self.program.classes[class.0 as usize].name.clone();
        if let Some(diagnostic) = self.unassigned_on_creation(class, span) {
            for argument in arguments {
                self.expression(argument);
            }
            return self.error(diagnostic, span);
        }
        let init = self.program.method(class, "__init__");
        let ty = self.program.instance_type(class);
        if let Type::Exception(exception) = &ty {
            let exception = exception.clone();
            return self.exception_made(exception, init, &name, (arguments, keywords), span);
        }
        let (init, arguments) = match init {
            // A call of `__init__` with overloads takes the arguments the first that fits
            // takes (TYP-35).
            Some(init)
                if let Some(overloaded) =
                    self.overloaded_call(init, 1, &name, (arguments, keywords), span) =>
            {
                match overloaded {
                    Ok((runs, bound, _)) => (Some(runs), bound),
                    Err(error) => return error,
                }
            }
            // `Self` in the parameters of `__init__` is the class made (TYP-36).
            Some(init)
                if let Some(bound) =
                    self.init_arguments((init, &ty), &name, (arguments, keywords), span) =>
            {
                match bound {
                    Ok(arguments) => (Some(init), arguments),
                    Err(error) => return error,
                }
            }
            Some(init) => match self.bind_arguments(init, 1, &name, arguments, keywords, span) {
                Ok(arguments) => (Some(init), arguments),
                Err(error) => return error,
            },
            None if arguments.is_empty() && keywords.is_empty() => (None, Vec::new()),
            // A class derived from `dict` or `list` without `__init__` takes what the
            // built-in's constructor takes (CLS-48).
            None if let Some(built_in) = super::built_in_class::built_in_of(&ty) => {
                let contents = self.built_in_contents(&built_in, (arguments, keywords), span);
                (None, vec![contents])
            }
            None => {
                for argument in arguments {
                    self.expression(argument);
                }
                return self.error(
                    Diagnostic::new(
                        DiagnosticCode::error(404),
                        span,
                        format!("`{name}` has no `__init__`, so it takes no arguments"),
                    )
                    .with_rule(RuleId::TYP_01),
                    span,
                );
            }
        };
        Self::typed(
            TypedExprKind::New {
                class,
                init,
                arguments,
            },
            ty,
            span,
        )
    }

    /// Checks `Class(arguments)` for an exception class: the arguments of its `__init__`, or
    /// positional arguments of any type without one, as its built-in base takes.
    fn exception_made(
        &mut self,
        exception: ExceptionClass,
        init: Option<crate::typed::FunctionId>,
        name: &str,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> TypedExpr {
        let ty = Type::Exception(exception.clone());
        match init {
            Some(function) if super::call_expression::unpacking(arguments, keywords).is_some() => {
                self.exception_init_unpacked(exception, function, name, (arguments, keywords), span)
            }
            Some(function) => {
                match self.bind_arguments(function, 1, name, arguments, keywords, span) {
                    Ok(bound) => {
                        // `BaseException.__new__` keeps the arguments given by position
                        // as `args`, before `__init__` runs; `OSError.__new__` keeps none
                        // (ADR-0034).
                        let kept = if exception.builtin().is_os_error() {
                            0
                        } else {
                            arguments.len()
                        };
                        let given: Vec<Type> = bound[..kept]
                            .iter()
                            .map(|argument| argument.value.ty.clone())
                            .collect();
                        self.program.record_creation(&exception, &given);
                        Self::typed(
                            TypedExprKind::NewException {
                                class: exception,
                                arguments: Vec::new(),
                                init: Some(Box::new(InitCall {
                                    function,
                                    arguments: bound,
                                    positional: arguments.len(),
                                })),
                            },
                            ty,
                            span,
                        )
                    }
                    Err(error) => error,
                }
            }
            None => self.exception_with_arguments(exception, arguments, keywords, span),
        }
    }

    /// Checks `receiver.name(arguments)` on an instance: a call of the method with the
    /// instance as its first argument.
    pub(super) fn instance_method_call(
        &mut self,
        receiver: TypedExpr,
        class: ClassId,
        name: &Identifier,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        // A value of some copy of a generic class calls through the copies (GEN-14).
        if let Some(root) = super::copy_view::view_root(&receiver.ty) {
            return self.view_call(receiver, root, name, (arguments, keywords), span);
        }
        let found = self.program.method(class, &name.name);
        if found.is_none()
            && let Some(call) = self.class_method_through_instance(
                receiver.clone(),
                (class, name),
                (arguments, keywords),
                span,
            )
        {
            return call;
        }
        if let Some(getter) = found.and(self.property_getter(class, &name.name)) {
            return self.property_call(
                receiver,
                (class, getter),
                name,
                (arguments, keywords),
                span,
            );
        }
        // A protocol's static method is reached through its dispatcher, which takes the value
        // (GEN-17).
        if let Some(method) = found.filter(|_| {
            self.is_static_method(class, &name.name) && !self.program.is_protocol(class)
        }) {
            return self.static_call_through_instance(
                receiver,
                (method, class, name),
                (arguments, keywords),
                span,
            );
        }
        let info = &self.program.classes[class.0 as usize];
        let Some(method) = found else {
            if let Some(index) = info.attribute(&name.name) {
                return self.attribute_call(
                    receiver,
                    (class, index),
                    name,
                    arguments,
                    keywords,
                    span,
                );
            }
            let message = format!("`{}` has no method `{}`", info.shown_name(), name.name);
            for argument in arguments {
                self.expression(argument);
            }
            return self.error(
                Diagnostic::new(DiagnosticCode::error(414), name.span, message)
                    .with_rule(RuleId::CLS_02),
                span,
            );
        };
        let qualified = format!("{}.{}", info.name, name.name);
        // An inherited method takes the instance as an instance of the class that defines it.
        let owner = self.program.signatures[method.0 as usize]
            .parameters
            .first()
            .map(|parameter| parameter.ty.clone());
        let receiver_type = receiver.ty.clone();
        let mut bound = vec![Argument {
            passed: crate::typed::Passed::Position,
            parameter: 0,
            value: Self::converted(receiver, owner.as_ref()),
        }];
        // A generic method with overloads runs as the copy its overload gives (TYP-35).
        let found = if self.program.overloads_of(method).is_some() {
            Ok((method, self.program.signatures[method.0 as usize].clone()))
        } else {
            let given = (arguments, keywords);
            self.method_target((class, &name.name), method, 1, &qualified, given, span)
        };
        let (target, signature) = match found {
            Ok(found) => found,
            Err(error) => return error,
        };
        // A method with overloads, or whose signature names `Self`, gives the result its
        // overload, or the instance's class, gives (TYP-29, TYP-30).
        if let Some(call) = self.method_call_by_signature(
            (target, &signature),
            (&receiver_type, bound.clone()),
            &qualified,
            (arguments, keywords),
            span,
        ) {
            return call;
        }
        match self.bind_to(&signature, 1, &qualified, arguments, keywords, span) {
            Ok(arguments) => bound.extend(arguments),
            Err(error) => return error,
        }
        let call = Self::typed(
            TypedExprKind::Call {
                function: target,
                arguments: bound,
                // A copy of a generic method is in a method table when a class derived from
                // its class defines the method again, which lowering finds (GEN-09).
                dispatch: true,
            },
            signature.returns.clone(),
            span,
        );
        // A method's guard narrows its first argument after the instance (TYP-37).
        self.guarded_call(call, (&qualified, 1), &signature.returns)
    }

    /// Checks `receiver.name(arguments)` of a static method through an instance.
    fn static_call_through_instance(
        &mut self,
        receiver: TypedExpr,
        (method, class, name): (crate::typed::FunctionId, ClassId, &Identifier),
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> TypedExpr {
        let call = self.static_call(method, class, name, arguments, keywords, span);
        // A class derived from the instance's may define the name again, so the object's
        // class decides through the static method's bridge (CLS-06).
        if let Some(call) = self.through_static_bridge(class, &name.name, &receiver, &call) {
            return call;
        }
        // A variable only names the class; any other instance is evaluated first for its
        // effects, as CPython evaluates it to find the method (CLS-25).
        if matches!(
            receiver.kind,
            TypedExprKind::Local(_) | TypedExprKind::ModuleVariable(_)
        ) || call.ty.has_error()
        {
            return call;
        }
        let ty = call.ty.clone();
        Self::typed(
            TypedExprKind::Sequence {
                first: Box::new(receiver),
                then: Box::new(call),
            },
            ty,
            span,
        )
    }

    /// Reports an assignment to an attribute declared `Final` other than its declaration in
    /// `__init__`; returns true when it reports one (TYP-08).
    pub(super) fn refuse_final_attribute(
        &mut self,
        class: ClassId,
        index: usize,
        span: Span,
    ) -> bool {
        let owner = self.program.declaring(class, index);
        let info = &self.program.classes[owner.0 as usize];
        let Some(&(_, declared)) = info.final_attributes.iter().find(|(at, _)| *at == index) else {
            return false;
        };
        if declared == span {
            return false;
        }
        let message = format!(
            "`{}.{}` is declared `Final`, so it is not assigned again",
            info.name, info.attributes[index].name
        );
        self.diagnostics.push(
            Diagnostic::new(DiagnosticCode::error(414), span, message)
                .with_rule(RuleId::TYP_08)
                .with_label(declared, "declared here"),
        );
        true
    }

    /// Returns true when the statement at `span` is a `Final` declaration that the class of
    /// `object` recorded from its `__init__` (TYP-08).
    pub(super) fn final_attribute_declaration(&self, object: &Expr, span: Span) -> bool {
        self.peek_type(object)
            .and_then(|ty| ty.class_id())
            .is_some_and(|class| {
                self.program.classes[class.0 as usize]
                    .final_attributes
                    .iter()
                    .any(|(_, declared)| *declared == span)
            })
    }
}
