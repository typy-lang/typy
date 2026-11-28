//! Lowers what a program does with `ctypes` classes and objects: each class it uses becomes
//! one entry of the module's table, and each use a call of the runtime's `cdata` functions
//! with the class's address (FFI-03, ADR-0048).

use typy_check::{CData, CDataExpr, CDataPlace, CType, CtypesFunction, Type, TypedExpr};
use typy_diagnostics::Span;
use typy_tyir::{
    CDataShape, Constant, CtypesValue, OptionalBase, RuntimeFunction, TyirCDataClass, TyirField,
    TyirType, TypeId, ValueId,
};

use crate::foreign_call::c_type;
use crate::function::FunctionLowerer;
use crate::ownership::Lowered;

/// The `ctypes` classes of a module, each once, in the order the lowering first meets them.
#[derive(Default)]
pub(crate) struct CDataClasses {
    classes: Vec<(CData, TyirCDataClass)>,
    /// The item classes of the arrays loops read, which may be made only when the program
    /// runs, so they are kept apart from the classes emitted (FFI-10).
    items: Vec<CData>,
}

impl CDataClasses {
    /// Returns the index of `class`, adding it, and the classes it holds, when new.
    pub(crate) fn intern(&mut self, class: &CData) -> u32 {
        if let Some(index) = self.classes.iter().position(|(each, _)| each == class) {
            return u32::try_from(index).unwrap_or(u32::MAX);
        }
        let (type_name, module) = match class {
            CData::Structure(structure) => (structure.name.clone(), structure.module.clone()),
            // CPython names an array's module as the one that made the class; one class of a
            // shape serves the whole program, so its module is the program's main one.
            CData::Array(..) => (class.class_name(), "__main__".to_owned()),
            _ => (class.class_name(), "ctypes".to_owned()),
        };
        let (shape, name) = match class {
            CData::Scalar(scalar) => (CDataShape::Scalar(c_type(*scalar)), class.class_name()),
            CData::Pointer(target) => {
                (CDataShape::Pointer(self.intern(target)), class.class_name())
            }
            // Only a class known when the program compiles is interned.
            CData::Array(item, length) => (
                CDataShape::Array(self.intern(item), u64::from(length.unwrap_or(0))),
                class.class_name(),
            ),
            // A structure's `repr` names its module.
            CData::Structure(structure) => {
                let fields = structure
                    .fields
                    .iter()
                    .map(|field| TyirField {
                        offset: field.offset,
                        class: self.intern(&field.class),
                    })
                    .collect();
                (
                    CDataShape::Structure(fields),
                    format!("{}.{}", structure.module, structure.name),
                )
            }
        };
        self.classes.push((
            class.clone(),
            TyirCDataClass {
                name,
                type_name,
                module,
                shape,
                size: class.size(),
                align: class.align(),
            },
        ));
        u32::try_from(self.classes.len() - 1).unwrap_or(u32::MAX)
    }

    /// Returns the index of `item`, the item class of an array a loop reads, adding it when
    /// new.
    pub(crate) fn remember(&mut self, item: &CData) -> u32 {
        let index = self
            .items
            .iter()
            .position(|each| each == item)
            .unwrap_or_else(|| {
                self.items.push(item.clone());
                self.items.len() - 1
            });
        u32::try_from(index).unwrap_or(u32::MAX)
    }

    /// Returns the item class at `index` that `remember` gave.
    pub(crate) fn remembered(&self, index: u32) -> &CData {
        &self.items[index as usize]
    }

    /// Returns the table of the module.
    pub(crate) fn into_table(self) -> Vec<TyirCDataClass> {
        self.classes.into_iter().map(|(_, class)| class).collect()
    }
}

/// Returns the class of a `ctypes` object of type `ty`.
fn class_of(ty: &Type) -> &CData {
    match ty {
        Type::CData(class) => class,
        _ => unreachable!("the checker gives a `ctypes` operation a `ctypes` object"),
    }
}

/// Returns the scalar type of a scalar object of type `ty`.
fn scalar_of(ty: &Type) -> CType {
    class_of(ty)
        .scalar()
        .unwrap_or_else(|| unreachable!("the checker reads the value of a scalar only"))
}

/// Returns the class of the items of a pointer or an array of type `ty`.
pub(crate) fn item_class(ty: &Type) -> &CData {
    class_of(ty)
        .item()
        .unwrap_or_else(|| unreachable!("the checker indexes a pointer or an array only"))
}

/// Returns how a function of `ctypes` held as a value is written: as a built-in function, as a
/// function written in Python, as `CDLL`'s class or as the loader, as CPython writes each.
pub(crate) const fn ctypes_value(function: CtypesFunction) -> CtypesValue {
    match function {
        CtypesFunction::Size | CtypesFunction::Reference | CtypesFunction::AddressOf => {
            CtypesValue::Builtin(function.name())
        }
        CtypesFunction::Pointer
        | CtypesFunction::PointerType
        | CtypesFunction::Cast
        | CtypesFunction::StringBuffer => CtypesValue::Function(function.name()),
        CtypesFunction::Library => CtypesValue::Library,
        CtypesFunction::Loader => CtypesValue::Loader,
    }
}

/// Returns the class a value of type `ty`, a `ctypes` class, is.
fn class_of_class(ty: &Type) -> &CData {
    match ty {
        Type::CDataClass(class) => class,
        _ => unreachable!("the checker gives a class expression the type of its class"),
    }
}

/// Returns the runtime function that reads, or with `write` writes, a structure's field of
/// class `class` as its text: an array of `c_char` or `c_wchar`; `None` for any other class.
fn field_text_function(class: &CData, write: bool) -> Option<RuntimeFunction> {
    let CData::Array(item, _) = class else {
        return None;
    };
    Some(match (item.as_ref(), write) {
        (CData::Scalar(CType::Char), false) => RuntimeFunction::CdataCharsValue,
        (CData::Scalar(CType::Char), true) => RuntimeFunction::CdataSetCharsField,
        (CData::Scalar(CType::WideChar), false) => RuntimeFunction::CdataWideCharsValue,
        (CData::Scalar(CType::WideChar), true) => RuntimeFunction::CdataSetWideCharsField,
        _ => return None,
    })
}

/// Returns the class of field `field` of a structure of type `ty`, with its offset.
fn field_of(ty: &Type, field: usize) -> (&CData, u64) {
    match class_of(ty) {
        CData::Structure(structure) => {
            let found = &structure.fields[field];
            (&found.class, found.offset)
        }
        _ => unreachable!("the checker reads a field of a structure only"),
    }
}

impl FunctionLowerer<'_> {
    /// Returns the address of `class`, as the runtime's functions take it.
    fn class_address(&mut self, class: &CData, span: Span) -> ValueId {
        let index = self.cdata_classes.intern(class);
        self.constant(Constant::CDataClass(index), span)
    }

    /// Lowers an expression on a `ctypes` class or object, whose result has type `ty`.
    pub(crate) fn cdata_expression(&mut self, cdata: &CDataExpr, ty: &Type, span: Span) -> Lowered {
        match cdata {
            CDataExpr::Function(function) => {
                let value = ctypes_value(*function);
                Self::borrowed(
                    self.constant(Constant::CtypesValue(value), span),
                    value.ty(),
                )
            }
            CDataExpr::Class => {
                let index = self.cdata_classes.intern(class_of_class(ty));
                Self::borrowed(
                    self.constant(Constant::CDataType(index), span),
                    TyirType::TYPE,
                )
            }
            CDataExpr::New(arguments) => self.new_cdata(ty, arguments, span),
            CDataExpr::NewStructure(fields) => self.new_structure(ty, fields, span),
            // The class of pointers to a class the program makes as it runs is made then
            // too (FFI-10).
            CDataExpr::Pointer(target) if !class_of(ty).is_static() => {
                self.cdata_call(RuntimeFunction::CdataPointerTo, &[target], span)
            }
            CDataExpr::Pointer(target) => {
                let class = class_of(ty);
                let target = self.expression(target);
                let class = self.class_address(class, span);
                let pointer = self.call_runtime(
                    RuntimeFunction::CdataPointer,
                    vec![class, target.value],
                    span,
                );
                self.release(target, span);
                pointer
            }
            CDataExpr::Value(object) => {
                let scalar = scalar_of(&object.ty);
                let object = self.expression(object);
                let value = self.read_scalar(object.value, scalar, span);
                self.release(object, span);
                value
            }
            CDataExpr::Field { object, field } => {
                let (class, offset) = field_of(&object.ty, *field);
                let object = self.expression(object);
                let view = self.field_view(object.value, (class, offset), span);
                // A field of `c_char` or `c_wchar` items reads as their text (FFI-10).
                let value = match field_text_function(class, false) {
                    Some(function) => {
                        let text = self.call_runtime(function, vec![view.value], span);
                        self.release(view, span);
                        text
                    }
                    None => self.read_place(view, class, span),
                };
                self.release(object, span);
                value
            }
            CDataExpr::Contents(object) => {
                self.cdata_unary(RuntimeFunction::CdataContents, object, span)
            }
            CDataExpr::Item { object, index } => {
                let item = item_class(&object.ty);
                let object = self.expression(object);
                let index = self.expression(index);
                let value = self.cdata_item_value(object.value, index.value, item, span);
                self.release(index, span);
                self.release(object, span);
                value
            }
            CDataExpr::Length(object) => {
                self.cdata_unary(RuntimeFunction::CdataLength, object, span)
            }
            CDataExpr::Size(object) => self.cdata_unary(RuntimeFunction::CdataSize, object, span),
            CDataExpr::Reference(object) => self.expression(object),
            CDataExpr::Text { object, raw } => {
                let function = match (item_class(&object.ty), raw) {
                    (CData::Scalar(CType::Char), false) => RuntimeFunction::CdataCharsValue,
                    (CData::Scalar(CType::Char), true) => RuntimeFunction::CdataCharsRaw,
                    _ => RuntimeFunction::CdataWideCharsValue,
                };
                self.cdata_unary(function, object, span)
            }
            made @ (CDataExpr::ArrayClass { .. }
            | CDataExpr::PointerClass(_)
            | CDataExpr::ClassSize(_)
            | CDataExpr::NewOf { .. }
            | CDataExpr::ReferenceValue { .. }
            | CDataExpr::Cast { .. }
            | CDataExpr::Address(_)
            | CDataExpr::StringBuffer { .. }
            | CDataExpr::Slice { .. }) => self.made_expression(made, ty, span),
        }
    }

    /// Calls `function` of the runtime with `object` and returns its result.
    fn cdata_unary(
        &mut self,
        function: RuntimeFunction,
        object: &TypedExpr,
        span: Span,
    ) -> Lowered {
        let object = self.expression(object);
        let result = self.call_runtime(function, vec![object.value], span);
        self.release(object, span);
        result
    }

    /// Makes an object of class `ty`, every byte zero, after evaluating `arguments`, then
    /// gives a scalar its value and an array its items in order; an item past the end raises
    /// `IndexError`, as CPython's does.
    fn new_cdata(&mut self, ty: &Type, arguments: &[TypedExpr], span: Span) -> Lowered {
        let class = class_of(ty);
        let values: Vec<Lowered> = arguments
            .iter()
            .map(|argument| self.expression(argument))
            .collect();
        let address = self.class_address(class, span);
        let object = self.call_runtime(RuntimeFunction::CdataNew, vec![address], span);
        self.fill_cdata(ty, &object, values, span);
        object
    }

    /// Gives `object`, a new object of class `ty`, its value, or its items in order.
    pub(crate) fn fill_cdata(
        &mut self,
        ty: &Type,
        object: &Lowered,
        values: Vec<Lowered>,
        span: Span,
    ) {
        let class = class_of(ty);
        if let CData::Array(item, _) = class {
            for (position, value) in values.into_iter().enumerate() {
                let index = self.constant(Constant::Int(position.to_string()), span);
                let place =
                    self.call_runtime(RuntimeFunction::CdataItem, vec![object.value, index], span);
                self.write_place(place, item, value, span);
            }
            return;
        }
        for value in values {
            self.write_place(Self::borrowed(object.value, object.ty), class, value, span);
        }
    }

    /// Makes a structure of class `ty`, every byte zero, after evaluating the values given
    /// for its fields, then assigns each field its value in the order they were given.
    fn new_structure(&mut self, ty: &Type, fields: &[(usize, TypedExpr)], span: Span) -> Lowered {
        let values: Vec<(usize, Lowered)> = fields
            .iter()
            .map(|(field, value)| (*field, self.expression(value)))
            .collect();
        let address = self.class_address(class_of(ty), span);
        let object = self.call_runtime(RuntimeFunction::CdataNew, vec![address], span);
        for (field, value) in values {
            let (class, offset) = field_of(ty, field);
            let view = self.field_view(object.value, (class, offset), span);
            self.write_field(view, class, value, span);
        }
        object
    }

    /// Writes `value` into `view`, a structure's field of class `class`, and releases both:
    /// the text of a field of `c_char` or `c_wchar` items, and as `write_place` writes it
    /// otherwise (FFI-10).
    fn write_field(&mut self, view: Lowered, class: &CData, value: Lowered, span: Span) {
        let Some(function) = field_text_function(class, true) else {
            return self.write_place(view, class, value, span);
        };
        self.call_runtime(function, vec![view.value, value.value], span);
        self.release(value, span);
        self.release(view, span);
    }

    /// Returns a new object of `class` over the field at `offset` of the structure `object`.
    fn field_view(
        &mut self,
        object: ValueId,
        (class, offset): (&CData, u64),
        span: Span,
    ) -> Lowered {
        let address = self.class_address(class, span);
        let offset = self.constant(Constant::Int(offset.to_string()), span);
        self.call_runtime(
            RuntimeFunction::CdataField,
            vec![object, address, offset],
            span,
        )
    }

    /// Returns item `index` of the pointer or array `object`, whose items are of class
    /// `item`: the value of a scalar, or an object over a structure.
    pub(crate) fn cdata_item_value(
        &mut self,
        object: ValueId,
        index: ValueId,
        item: &CData,
        span: Span,
    ) -> Lowered {
        let place = self.call_runtime(RuntimeFunction::CdataItem, vec![object, index], span);
        self.read_place(place, item, span)
    }

    /// Returns what `place`, an object of class `class` over a field or an item, gives when
    /// read: a scalar's value, after `place` is released, or `place` itself.
    fn read_place(&mut self, place: Lowered, class: &CData, span: Span) -> Lowered {
        let Some(scalar) = class.scalar() else {
            return place;
        };
        let value = self.read_scalar(place.value, scalar, span);
        self.release(place, span);
        value
    }

    /// Writes `value` into `place`, an object of class `class`, and releases both: a scalar
    /// converted as `ctypes` converts it, a structure or an array copied, and a pointer's
    /// address, or null for `None`.
    fn write_place(&mut self, place: Lowered, class: &CData, value: Lowered, span: Span) {
        match class {
            CData::Scalar(scalar) => self.write_scalar(place.value, *scalar, value, span),
            // A class the program makes as it runs may differ from the place's in length, which
            // the write checks (FFI-10).
            CData::Pointer(_) => {
                let ty = TyirType::Optional(OptionalBase::Object(TypeId::CDATA));
                let pointer = self.optional_of(value, ty, span);
                self.call_runtime(
                    RuntimeFunction::CdataSetPointerChecked,
                    vec![place.value, pointer.value],
                    span,
                );
                self.release(value, span);
            }
            CData::Array(..) | CData::Structure(_) => {
                self.call_runtime(
                    RuntimeFunction::CdataCopyChecked,
                    vec![place.value, value.value],
                    span,
                );
                self.release(value, span);
            }
        }
        self.release(place, span);
    }

    /// Returns the value of the scalar `object` of type `scalar`, as `ctypes` gives it.
    fn read_scalar(&mut self, object: typy_tyir::ValueId, scalar: CType, span: Span) -> Lowered {
        let function = match scalar {
            CType::Float | CType::Double => RuntimeFunction::CdataGetFloat,
            CType::Bool => RuntimeFunction::CdataGetBool,
            CType::CharPointer => RuntimeFunction::CdataGetBytes,
            CType::VoidPointer => RuntimeFunction::CdataGetAddress,
            CType::Char => RuntimeFunction::CdataGetChar,
            CType::WideChar => RuntimeFunction::CdataGetWideChar,
            CType::WideCharPointer => RuntimeFunction::CdataGetWideText,
            _ => RuntimeFunction::CdataGetInt,
        };
        self.call_runtime(function, vec![object], span)
    }

    /// Writes `value` into the scalar `object` of type `scalar`, converted as `ctypes`
    /// converts it, and releases it.
    fn write_scalar(
        &mut self,
        object: typy_tyir::ValueId,
        scalar: CType,
        value: Lowered,
        span: Span,
    ) {
        let (function, converted) = match scalar {
            CType::Float | CType::Double => {
                (RuntimeFunction::CdataSetFloat, self.float_of(value, span))
            }
            CType::Bool => {
                let truth = self.truth(value, span);
                (
                    RuntimeFunction::CdataSetBool,
                    Self::borrowed(truth, TyirType::Bool),
                )
            }
            CType::CharPointer => {
                let ty = TyirType::Optional(OptionalBase::Object(typy_tyir::TypeId::BYTES));
                (
                    RuntimeFunction::CdataSetBytes,
                    self.optional_of(value, ty, span),
                )
            }
            CType::VoidPointer => {
                let ty = TyirType::Optional(OptionalBase::Int);
                let number = if value.ty == TyirType::Bool {
                    self.int_of(value, span)
                } else {
                    value
                };
                (
                    RuntimeFunction::CdataSetAddress,
                    self.optional_of(number, ty, span),
                )
            }
            // A `c_char` takes one byte of `bytes`, or an `int` in `range(256)` (FFI-10).
            CType::Char if value.ty == TyirType::BYTES => (
                RuntimeFunction::CdataSetCharBytes,
                Self::borrowed(value.value, value.ty),
            ),
            CType::Char => (RuntimeFunction::CdataSetCharInt, self.int_of(value, span)),
            CType::WideChar => (
                RuntimeFunction::CdataSetWideChar,
                Self::borrowed(value.value, value.ty),
            ),
            // A `c_wchar_p` takes a `str` or `None`, or an `int` address as a `c_void_p` does.
            CType::WideCharPointer if matches!(value.ty, TyirType::Int | TyirType::Bool) => {
                let ty = TyirType::Optional(OptionalBase::Int);
                let number = self.int_of(value, span);
                (
                    RuntimeFunction::CdataSetAddress,
                    self.optional_of(number, ty, span),
                )
            }
            CType::WideCharPointer => {
                let ty = TyirType::Optional(OptionalBase::Object(typy_tyir::TypeId::STR));
                (
                    RuntimeFunction::CdataSetWideText,
                    self.optional_of(value, ty, span),
                )
            }
            _ => (RuntimeFunction::CdataSetInt, self.int_of(value, span)),
        };
        self.call_runtime(function, vec![object, converted.value], span);
        // A conversion may give the value itself back; each is released once.
        if converted.value != value.value {
            self.release(converted, span);
        }
        self.release(value, span);
    }

    /// Returns `value` as the optional type `ty`: `None` of it for `None`, the value borrowed
    /// as it is when it already is one, and the value wrapped otherwise, borrowing it.
    pub(crate) fn optional_of(&mut self, value: Lowered, ty: TyirType, span: Span) -> Lowered {
        if value.ty == TyirType::Unit {
            return Self::borrowed(self.none_of(ty, span), ty);
        }
        if value.ty == ty {
            return Self::borrowed(value.value, ty);
        }
        let wrapped = self.builder.push_value(
            typy_tyir::Operation::Wrap {
                value: value.value,
                ty,
            },
            ty,
            span,
        );
        Self::borrowed(wrapped, ty)
    }

    /// Stores `value` into the value, an item or a field of `object`, evaluated after it, as
    /// CPython does; the value is released.
    pub(crate) fn assign_cdata(
        &mut self,
        object: &TypedExpr,
        place: &CDataPlace,
        value: Lowered,
        span: Span,
    ) {
        let ty = object.ty.clone();
        let object = self.expression(object);
        match place {
            CDataPlace::Value => {
                let class = class_of(&ty);
                self.write_place(Self::borrowed(object.value, object.ty), class, value, span);
            }
            CDataPlace::Item(index) => {
                let index = self.expression(index);
                let item = self.call_runtime(
                    RuntimeFunction::CdataItem,
                    vec![object.value, index.value],
                    span,
                );
                self.write_place(item, item_class(&ty), value, span);
                self.release(index, span);
            }
            CDataPlace::Field(field) => {
                let (class, offset) = field_of(&ty, *field);
                let view = self.field_view(object.value, (class, offset), span);
                self.write_field(view, class, value, span);
            }
            CDataPlace::Text { raw } => {
                let function = match (item_class(&ty), raw) {
                    (CData::Scalar(CType::Char), false) => RuntimeFunction::CdataSetCharsValue,
                    (CData::Scalar(CType::Char), true) => RuntimeFunction::CdataSetCharsRaw,
                    _ => RuntimeFunction::CdataSetWideCharsValue,
                };
                self.call_runtime(function, vec![object.value, value.value], span);
                self.release(value, span);
            }
            CDataPlace::Contents => {
                self.call_runtime(
                    RuntimeFunction::CdataSetContents,
                    vec![object.value, value.value],
                    span,
                );
                self.release(value, span);
            }
        }
        self.release(object, span);
    }
}
