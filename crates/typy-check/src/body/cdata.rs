//! Checks what a program does with `ctypes` classes and objects: makes a class with
//! `POINTER(T)` and `T * length`, makes an object by calling a class or `pointer`, reads and
//! assigns its `value`, `contents` and items, measures it with `len` and `sizeof`, and passes
//! it by reference (FFI-03, ADR-0048).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Identifier, Keyword};

use super::BodyChecker;
use super::builtin_module::{BuiltinName, ModuleFunction};
use std::sync::Arc;

use crate::ctypes::{CData, CType, CtypesFunction, StructureClass};
use crate::typed::{AssignTarget, CDataExpr, CDataPlace, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

/// Returns the error for a `ctypes` use whose types do not fit, as CPython's `TypeError`.
fn mismatch(code: u16, span: Span, message: String) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::error(code), span, message).with_rule(RuleId::FFI_03)
}

impl BodyChecker<'_> {
    /// Returns `class`, such as `ctypes.c_int`, as a value, which holds nothing.
    pub(super) fn cdata_class(class: CData, span: Span) -> TypedExpr {
        Self::typed(
            TypedExprKind::CData(CDataExpr::Class),
            Type::CDataClass(class),
            span,
        )
    }

    /// Returns the function of `ctypes` that `function` names, as `ctypes.byref` or an
    /// imported `byref`, when no local name hides it.
    fn ctypes_function_of(&self, function: &Expr) -> Option<CtypesFunction> {
        let found = match function {
            Expr::Name { id, .. } if !self.locals.contains_key(id) => {
                self.program.module_functions.get(id).copied()
            }
            Expr::Attribute {
                value, attribute, ..
            } if self.module_of(value).as_deref() == Some("ctypes") => match self
                .program
                .builtin_lookup("ctypes", &attribute.name, attribute.span)
            {
                Ok(BuiltinName::Function(function)) => Some(function),
                _ => None,
            },
            _ => None,
        };
        match found {
            Some(ModuleFunction::Ctypes(function)) => Some(function),
            _ => None,
        }
    }

    /// Checks an argument of a C function: `ctypes.byref(object)` is the object passed by
    /// reference, and any other argument is a value.
    pub(super) fn foreign_argument(&mut self, argument: &Expr) -> TypedExpr {
        let Expr::Call {
            function,
            arguments,
            keywords,
            span,
        } = argument
        else {
            return self.expression(argument);
        };
        if self.ctypes_function_of(function) != Some(CtypesFunction::Reference) {
            return self.expression(argument);
        }
        // `byref` with an offset is the value a C function takes as a pointer (FFI-10).
        let ([object], []) = (arguments.as_slice(), keywords.as_slice()) else {
            return self.reference_value(arguments, keywords, *span);
        };
        let object = self.expression(object);
        match &object.ty {
            Type::CData(_) => {
                let ty = object.ty.clone();
                Self::typed(
                    TypedExprKind::CData(CDataExpr::Reference(Box::new(object))),
                    ty,
                    *span,
                )
            }
            Type::Error => object,
            other => {
                let message = format!(
                    "`ctypes.byref` takes a `ctypes` object, and {} is given",
                    other.with_article()
                );
                self.error(mismatch(404, object.span, message), *span)
            }
        }
    }

    /// Returns the error for a call of a function of `ctypes` with other than `wanted`
    /// positional arguments, after checking them.
    fn ctypes_arity(
        &mut self,
        name: &str,
        wanted: &str,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        for argument in arguments {
            self.expression(argument);
        }
        let given = arguments.len() + keywords.len();
        let message = format!(
            "`{name}` takes {wanted} positional argument{}, and {given} {} given",
            if wanted == "1" { "" } else { "s" },
            if given == 1 { "is" } else { "are" }
        );
        self.error(mismatch(404, span, message), span)
    }

    /// Checks a call of a function of `ctypes`: `POINTER`, `pointer` and `sizeof` of one
    /// argument, `byref`, `cast`, `addressof` and `create_string_buffer`, and `CDLL` or `cdll`
    /// reached through a value, which declares no library.
    pub(super) fn ctypes_call(
        &mut self,
        function: CtypesFunction,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        match function {
            CtypesFunction::Cast => return self.ctypes_cast(arguments, keywords, span),
            CtypesFunction::AddressOf => return self.ctypes_address(arguments, keywords, span),
            CtypesFunction::StringBuffer => return self.string_buffer(arguments, keywords, span),
            CtypesFunction::Reference => return self.reference_value(arguments, keywords, span),
            CtypesFunction::Library | CtypesFunction::Loader => {
                return self.misplaced_library(arguments, span);
            }
            _ => {}
        }
        let name = function.name();
        let ([argument], []) = (arguments, keywords) else {
            return self.ctypes_arity(&format!("ctypes.{name}"), "1", arguments, keywords, span);
        };
        let argument = self.expression_or_class(argument);
        if argument.ty.has_error() {
            return argument;
        }
        match function {
            CtypesFunction::PointerType => match argument.ty.clone() {
                Type::CDataClass(target) if target.is_static() => {
                    Self::cdata_class(CData::Pointer(Box::new(target)), span)
                }
                // The class of pointers to a class the program makes when it runs is made
                // then too (FFI-10).
                Type::CDataClass(target) => Self::typed(
                    TypedExprKind::CData(CDataExpr::PointerClass(Box::new(argument))),
                    Type::CDataClass(CData::Pointer(Box::new(target))),
                    span,
                ),
                other => {
                    let message = format!(
                        "`ctypes.POINTER` takes a `ctypes` class, and {} is given",
                        other.with_article()
                    );
                    self.error(mismatch(404, span, message), span)
                }
            },
            CtypesFunction::Pointer => self.pointer_to(argument, span),
            CtypesFunction::Size => match argument.ty.clone() {
                Type::CDataClass(class) if class.is_static() => Self::typed(
                    TypedExprKind::Constant(TypedConstant::Int(class.size().to_string())),
                    Type::Int,
                    span,
                ),
                Type::CDataClass(_) => Self::typed(
                    TypedExprKind::CData(CDataExpr::ClassSize(Box::new(argument))),
                    Type::Int,
                    span,
                ),
                Type::CData(_) => Self::typed(
                    TypedExprKind::CData(CDataExpr::Size(Box::new(argument))),
                    Type::Int,
                    span,
                ),
                other => {
                    let message = format!(
                        "`ctypes.sizeof` takes a `ctypes` class or object, and {} has no size",
                        other.with_article()
                    );
                    self.error(mismatch(404, span, message), span)
                }
            },
            CtypesFunction::Cast
            | CtypesFunction::AddressOf
            | CtypesFunction::StringBuffer
            | CtypesFunction::Reference
            | CtypesFunction::Library
            | CtypesFunction::Loader => unreachable!("checked above"),
        }
    }

    /// Returns a new pointer to `target`, as `ctypes.pointer(target)` makes it.
    fn pointer_to(&mut self, target: TypedExpr, span: Span) -> TypedExpr {
        match &target.ty {
            Type::CData(class) => {
                let ty = Type::CData(CData::Pointer(Box::new(class.clone())));
                Self::typed(
                    TypedExprKind::CData(CDataExpr::Pointer(Box::new(target))),
                    ty,
                    span,
                )
            }
            Type::Error => target,
            other => {
                let message = format!(
                    "`ctypes.pointer` takes a `ctypes` object, and {} is given",
                    other.with_article()
                );
                self.error(mismatch(404, target.span, message), span)
            }
        }
    }

    /// Checks `class(arguments)` of `class`, a class value: as `cdata_new` does, reading the
    /// class from the value when the program makes it as it runs (FFI-10).
    pub(super) fn cdata_new_value(
        &mut self,
        class: TypedExpr,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let Type::CDataClass(of) = class.ty.clone() else {
            unreachable!("the caller gives a class value")
        };
        // A structure is made of the class the value holds, through its `__init__` (FFI-11).
        if let CData::Structure(structure) = &of {
            return self.structure_new(class, structure, (arguments, keywords), span);
        }
        let made = self.cdata_new(&of, arguments, keywords, span);
        if of.is_static() {
            return made;
        }
        match made.kind {
            TypedExprKind::CData(CDataExpr::New(values)) => Self::typed(
                TypedExprKind::CData(CDataExpr::NewOf {
                    class: Box::new(class),
                    arguments: values,
                }),
                made.ty,
                span,
            ),
            _ => made,
        }
    }

    /// Checks `class(arguments)`: a scalar takes its value, or none for zero; an array its
    /// items, the rest zero; a pointer class the object it points to, or none for null; a
    /// structure its fields' values.
    pub(super) fn cdata_new(
        &mut self,
        class: &CData,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let name = class.class_name();
        if let CData::Structure(structure) = class {
            return self.new_structure(structure, arguments, keywords, span);
        }
        if let Some(keyword) = keywords.first() {
            for argument in arguments {
                self.expression(argument);
            }
            let message = format!("`{name}` takes positional arguments only");
            return self.error(mismatch(404, keyword.span, message), span);
        }
        let ty = Type::CData(class.clone());
        let (stored, what) = match class {
            CData::Pointer(target) => return self.new_pointer((target, &name), arguments, span),
            CData::Scalar(_) if arguments.len() > 1 => {
                return self.ctypes_arity(&name, "0 or 1", arguments, keywords, span);
            }
            CData::Array(item, _) => (item.as_ref(), format!("an item of `{name}` is")),
            _ => (class, format!("the value of `{name}` is")),
        };
        // An array given more items than it holds raises `IndexError` when it is made, as
        // CPython's does.
        let values: Vec<TypedExpr> = arguments
            .iter()
            .map(|argument| {
                let value = self.expression(argument);
                self.check_value(stored, &value.ty, (404, value.span), &what);
                value
            })
            .collect();
        Self::typed(TypedExprKind::CData(CDataExpr::New(values)), ty, span)
    }

    /// Checks `POINTER(T)()`, a null pointer, or `POINTER(T)(target)`, a pointer to an object
    /// of `T`.
    fn new_pointer(
        &mut self,
        (target, name): (&CData, &str),
        arguments: &[Expr],
        span: Span,
    ) -> TypedExpr {
        let ty = Type::CData(CData::Pointer(Box::new(target.clone())));
        match arguments {
            [] => Self::typed(TypedExprKind::CData(CDataExpr::New(Vec::new())), ty, span),
            [argument] => {
                let argument = self.expression(argument);
                if !argument.ty.has_error() && argument.ty != Type::CData(target.clone()) {
                    let message = format!(
                        "`{name}` takes a `{}`, and {} is given",
                        target.class_name(),
                        argument.ty.with_article()
                    );
                    return self.error(mismatch(404, argument.span, message), span);
                }
                self.pointer_to(argument, span)
            }
            _ => self.ctypes_arity(name, "0 or 1", arguments, &[], span),
        }
    }

    /// Checks `S(arguments)` of a structure class: positional arguments give the fields in
    /// order, and keywords give fields by name, each once.
    fn new_structure(
        &mut self,
        structure: &StructureClass,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let structure = Arc::new(structure.clone());
        let class = Self::cdata_class(CData::Structure(Arc::clone(&structure)), span);
        self.structure_new(class, &structure, (arguments, keywords), span)
    }

    /// Returns the values `arguments` and `keywords` give the fields of `structure`, each with
    /// the field's position: positional ones in field order, then keywords by name, each field
    /// once, as `Structure.__init__` takes them.
    pub(super) fn structure_values(
        &mut self,
        structure: &StructureClass,
        arguments: &[Expr],
        keywords: &[Keyword],
    ) -> Vec<(usize, TypedExpr)> {
        let name = &structure.name;
        let mut given: Vec<(usize, TypedExpr)> = Vec::new();
        for (position, argument) in arguments.iter().enumerate() {
            let value = self.expression(argument);
            let Some(field) = structure.fields().get(position) else {
                let message = format!(
                    "`{name}` has {} field{}, and {} positional arguments are given",
                    structure.fields().len(),
                    if structure.fields().len() == 1 {
                        ""
                    } else {
                        "s"
                    },
                    arguments.len()
                );
                self.diagnostics.push(mismatch(404, value.span, message));
                continue;
            };
            let what = format!("the field `{}` of `{name}` is", field.name);
            self.check_field(&field.class, &value.ty, (404, value.span), &what);
            given.push((position, value));
        }
        for keyword in keywords {
            let value = self.expression(&keyword.value);
            // The subset check refuses `**` before a call is checked, so a keyword has a name.
            let field_name = keyword
                .name
                .as_ref()
                .map_or("**", |field_name| field_name.name.as_str());
            let Some((position, field)) = structure.field(field_name) else {
                let message = format!("`{name}` has no field `{field_name}`");
                self.diagnostics.push(mismatch(404, keyword.span, message));
                continue;
            };
            if given.iter().any(|(each, _)| *each == position) {
                let message = format!("the field `{}` of `{name}` is given twice", field.name);
                self.diagnostics.push(mismatch(404, keyword.span, message));
                continue;
            }
            let what = format!("the field `{}` of `{name}` is", field.name);
            self.check_field(&field.class, &value.ty, (404, value.span), &what);
            given.push((position, value));
        }
        given
    }

    /// Reports a value of type `ty` that a structure's field of class `class` does not take:
    /// `bytes` for an array of `c_char`, a `str` for an array of `c_wchar`, and for any other
    /// class what `check_value` takes (FFI-10).
    fn check_field(&mut self, class: &CData, ty: &Type, (code, span): (u16, Span), what: &str) {
        let Some(wanted) = class.field_text() else {
            return self.check_value(class, ty, (code, span), what);
        };
        if !ty.has_error() && !ty.is_assignable_to(&wanted) {
            let message = format!(
                "{what} {}, where it takes {}",
                ty.with_article(),
                wanted.with_article()
            );
            self.diagnostics.push(mismatch(code, span, message));
        }
    }

    /// Reports a value of type `ty` that a place of class `class` does not take, with `code`
    /// at `span`: a scalar takes what `ctypes` converts, and a `c_bool` any value with a
    /// truth; a structure or an array an object of its class, whose bytes are copied; a
    /// pointer one of its class, or `None`.
    fn check_value(&mut self, class: &CData, ty: &Type, (code, span): (u16, Span), what: &str) {
        if ty.has_error() {
            return;
        }
        let takes = match class {
            CData::Scalar(CType::Bool) => {
                if !ty.is_truth_testable() {
                    let message =
                        format!("{what} {}, whose truth cannot be tested", ty.with_article());
                    self.diagnostics.push(
                        Diagnostic::new(DiagnosticCode::error(304), span, message)
                            .with_rule(RuleId::EXP_10),
                    );
                }
                return;
            }
            CData::Scalar(scalar) => {
                if scalar.stores(ty) {
                    return;
                }
                scalar.stored_types().to_owned()
            }
            CData::Pointer(_) => {
                if *ty == Type::NoneType || matches!(ty, Type::CData(given) if class.may_be(given))
                {
                    return;
                }
                format!("a `{}` or `None`", class.class_name())
            }
            CData::Array(..) | CData::Structure(_) => {
                if matches!(ty, Type::CData(given) if class.may_be(given)) {
                    return;
                }
                format!("a `{}`", class.class_name())
            }
        };
        let message = format!("{what} {}, where it takes {takes}", ty.with_article());
        self.diagnostics.push(mismatch(code, span, message));
    }

    /// Checks `class * length` or `length * class`: of an item class and an integer literal
    /// known when the program compiles, the class is too; of any other, the program makes the
    /// class when it runs, and a negative length raises `ValueError` then (FFI-10).
    pub(super) fn cdata_array_class(
        &mut self,
        class: TypedExpr,
        length: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        if length.ty.has_error() {
            return length;
        }
        let Type::CDataClass(item) = class.ty.clone() else {
            unreachable!("the caller gives an item class")
        };
        let literal = match &length.kind {
            TypedExprKind::Constant(TypedConstant::Int(digits)) => digits.parse::<u32>().ok(),
            _ => None,
        };
        if let Some(count) = literal
            && item.is_static()
        {
            return Self::cdata_class(CData::Array(Box::new(item), Some(count)), span);
        }
        let length = self.expected(length, &Type::Int, "the length of an array");
        Self::typed(
            TypedExprKind::CData(CDataExpr::ArrayClass {
                class: Box::new(class),
                length: Box::new(length),
            }),
            Type::CDataClass(CData::Array(Box::new(item), literal)),
            span,
        )
    }

    /// Checks `object.value`, `pointer.contents` and `structure.field`, where `object` is of
    /// class `class`.
    pub(super) fn cdata_attribute(
        &mut self,
        (object, class): (TypedExpr, CData),
        attribute: &Identifier,
        span: Span,
    ) -> TypedExpr {
        match (attribute.name.as_str(), &class) {
            ("value", CData::Scalar(scalar)) => Self::typed(
                TypedExprKind::CData(CDataExpr::Value(Box::new(object))),
                scalar.result_type(),
                span,
            ),
            ("contents", CData::Pointer(target)) => Self::typed(
                TypedExprKind::CData(CDataExpr::Contents(Box::new(object))),
                Type::CData(*target.clone()),
                span,
            ),
            (name @ ("value" | "raw"), CData::Array(item, _))
                if let Some(ty) = text_type(item, name == "raw") =>
            {
                let raw = name == "raw";
                Self::typed(
                    TypedExprKind::CData(CDataExpr::Text {
                        object: Box::new(object),
                        raw,
                    }),
                    ty,
                    span,
                )
            }
            (name, CData::Structure(structure)) if let Some(path) = structure.path(name) => {
                let (object, owner, field) = Self::field_owner(object, structure, &path, span);
                let found = &owner.fields()[field];
                let ty = found
                    .class
                    .field_text()
                    .unwrap_or_else(|| found.class.result_type());
                Self::typed(
                    TypedExprKind::CData(CDataExpr::Field {
                        object: Box::new(object),
                        field,
                    }),
                    ty,
                    span,
                )
            }
            (_, CData::Structure(structure)) => {
                let structure = Arc::clone(structure);
                if let Some(read) = self.structure_attribute(object, &structure, attribute, span) {
                    read
                } else {
                    let error = no_attribute(&class, &attribute.name, attribute.span);
                    self.error(error, span)
                }
            }
            (name, _) => {
                let error = no_attribute(&class, name, attribute.span);
                self.error(error, span)
            }
        }
    }

    /// Returns the object that holds the field `path` leads to in `object`, of class
    /// `structure`, with that object's class and the field's position in it: `object` itself,
    /// or an object over each field `_anonymous_` names on the way (FFI-11).
    fn field_owner(
        object: TypedExpr,
        structure: &Arc<StructureClass>,
        path: &[usize],
        span: Span,
    ) -> (TypedExpr, Arc<StructureClass>, usize) {
        let mut object = object;
        let mut owner = Arc::clone(structure);
        let (last, through) = path.split_last().unwrap_or((&0, &[]));
        for position in through {
            let CData::Structure(inner) = owner.fields()[*position].class.clone() else {
                unreachable!("an anonymous field holds a structure or a union")
            };
            object = Self::typed(
                TypedExprKind::CData(CDataExpr::Field {
                    object: Box::new(object),
                    field: *position,
                }),
                Type::CData(CData::Structure(Arc::clone(&inner))),
                span,
            );
            owner = inner;
        }
        (object, owner, *last)
    }

    /// Checks `object[index]` of a pointer or an array of class `class`: the value of a
    /// scalar item, or an object over a structure item.
    pub(super) fn cdata_item(
        &mut self,
        (object, class): (TypedExpr, &CData),
        index: &Expr,
        span: Span,
    ) -> TypedExpr {
        if let Expr::Slice {
            lower, upper, step, ..
        } = index
        {
            return self.cdata_slice((object, class), [lower, upper, step], span);
        }
        let index = self.expression(index);
        let index = self.expected(index, &Type::Int, "an index");
        let Some(item) = self.indexed_item(class, &index, span) else {
            return Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            );
        };
        Self::typed(
            TypedExprKind::CData(CDataExpr::Item {
                object: Box::new(object),
                index: Box::new(index),
            }),
            item.result_type(),
            span,
        )
    }

    /// Checks `object[start:stop:step]` of a pointer or an array of class `class`: `bytes` of
    /// `c_char` items, a `str` of `c_wchar` items, and a list of the values of other items
    /// (FFI-10).
    fn cdata_slice(
        &mut self,
        (object, class): (TypedExpr, &CData),
        bounds: [&Option<Box<Expr>>; 3],
        span: Span,
    ) -> TypedExpr {
        let bounds = bounds.map(|bound| {
            bound.as_deref().map(|bound| {
                let bound = self.expression(bound);
                Box::new(self.slice_bound(bound))
            })
        });
        let Some(item) = class.item() else {
            let message = format!("a `{}` cannot be sliced", class.class_name());
            return self.error(mismatch(401, span, message), span);
        };
        let ty = match item {
            CData::Scalar(CType::Char) => Type::Bytes,
            CData::Scalar(CType::WideChar) => Type::Str,
            other => Type::List(Box::new(other.result_type())),
        };
        Self::typed(
            TypedExprKind::CData(CDataExpr::Slice {
                object: Box::new(object),
                bounds,
            }),
            ty,
            span,
        )
    }

    /// Returns the class of the items `object[index]` reads of an object of class `class`,
    /// after reporting a class that has no items or an index that is not an `int`.
    fn indexed_item<'class>(
        &mut self,
        class: &'class CData,
        index: &TypedExpr,
        span: Span,
    ) -> Option<&'class CData> {
        self.expect(index, Type::Int, "an index");
        let item = class.item();
        if item.is_none() {
            let message = format!("a `{}` cannot be indexed", class.class_name());
            self.diagnostics.push(mismatch(401, span, message));
        }
        item
    }

    /// Checks `object[index] = value` of a pointer or an array, where `value` is of type `ty`.
    pub(super) fn cdata_item_target(
        &mut self,
        (object, class): (TypedExpr, &CData),
        index: TypedExpr,
        ty: &Type,
        span: Span,
    ) -> Option<AssignTarget> {
        let index = self.expected(index, &Type::Int, "an index");
        let item = self.indexed_item(class, &index, span)?;
        let what = format!("an item of `{}` is assigned", object.ty);
        self.check_value(item, ty, (402, span), &what);
        Some(AssignTarget::CData {
            object: Box::new(object),
            place: CDataPlace::Item(Box::new(index)),
        })
    }

    /// Checks `object.value = value`, `structure.field = value` and `pointer.contents = value`,
    /// where `value` is of type `ty`.
    pub(super) fn cdata_attribute_target(
        &mut self,
        (object, class): (TypedExpr, CData),
        attribute: &Identifier,
        ty: &Type,
        span: Span,
    ) -> Option<AssignTarget> {
        let place = match (attribute.name.as_str(), &class) {
            ("value", CData::Scalar(_)) => {
                let what = format!("the value of `{}` is assigned", class.class_name());
                self.check_value(&class, ty, (402, span), &what);
                CDataPlace::Value
            }
            (name, CData::Structure(structure)) if let Some(path) = structure.path(name) => {
                let (owner_object, owner, field) =
                    Self::field_owner(object, structure, &path, span);
                let found = &owner.fields()[field];
                let what = format!("the field `{name}` of `{}` is assigned", structure.name);
                self.check_field(&found.class, ty, (402, span), &what);
                return Some(AssignTarget::CData {
                    object: Box::new(owner_object),
                    place: CDataPlace::Field(field),
                });
            }
            // CPython points the pointer at any `ctypes` object (FFI-10).
            ("contents", CData::Pointer(_)) => {
                if !ty.has_error() && !matches!(ty, Type::CData(_)) {
                    let message = format!(
                        "the `contents` of `{}` takes a `ctypes` object, and this is {}",
                        class.class_name(),
                        ty.with_article()
                    );
                    self.diagnostics.push(mismatch(402, span, message));
                }
                CDataPlace::Contents
            }
            (name @ ("value" | "raw"), CData::Array(item, _))
                if let Some(wanted) = text_type(item, name == "raw") =>
            {
                if !ty.has_error() && !ty.is_assignable_to(&wanted) {
                    let message = format!(
                        "the `{name}` of `{}` takes {}, and this is {}",
                        class.class_name(),
                        wanted.with_article(),
                        ty.with_article()
                    );
                    self.diagnostics.push(mismatch(402, span, message));
                }
                CDataPlace::Text { raw: name == "raw" }
            }
            (_, CData::Structure(structure)) => {
                let structure = Arc::clone(structure);
                return self.structure_member_target(object, &structure, attribute, ty, span);
            }
            (name, _) => {
                self.diagnostics
                    .push(no_attribute(&class, name, attribute.span));
                return None;
            }
        };
        Some(AssignTarget::CData {
            object: Box::new(object),
            place,
        })
    }
}

/// Returns the type of the `value`, or with `raw` the `raw`, of an array of `item`: `bytes`
/// of `c_char`, and a `str` for the `value` of `c_wchar`; `None` for an array with neither.
fn text_type(item: &CData, raw: bool) -> Option<Type> {
    match item {
        CData::Scalar(CType::Char) => Some(Type::Bytes),
        CData::Scalar(CType::WideChar) if !raw => Some(Type::Str),
        _ => None,
    }
}

/// Returns the error for an attribute a `ctypes` object does not have.
fn no_attribute(class: &CData, name: &str, span: Span) -> Diagnostic {
    let message = match class {
        CData::Structure(structure) => format!("`{}` has no field `{name}`", structure.name),
        other => format!(
            "a `{}` has no attribute `{name}` in TyPy",
            other.class_name()
        ),
    };
    mismatch(412, span, message)
}
