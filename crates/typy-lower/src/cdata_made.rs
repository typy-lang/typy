//! Lowers the `ctypes` operations whose classes or addresses the program has only when it
//! runs: a class made then, an object of one, `byref` as a value, `cast`, `addressof`,
//! `create_string_buffer` and slices of arrays and pointers (FFI-10).

use typy_check::{CData, CDataExpr, CType, Type, TypedExpr};
use typy_diagnostics::Span;
use typy_tyir::{Constant, OptionalBase, RuntimeFunction, TyirType, TypeId, ValueId};

use crate::function::FunctionLowerer;
use crate::ownership::Lowered;

impl FunctionLowerer<'_> {
    /// Lowers an expression on a `ctypes` class the program makes as it runs, or on an
    /// address, whose result has type `ty`.
    pub(crate) fn made_expression(&mut self, cdata: &CDataExpr, ty: &Type, span: Span) -> Lowered {
        match cdata {
            CDataExpr::ArrayClass { class, length } => {
                self.cdata_call(RuntimeFunction::CdataArrayClass, &[class, length], span)
            }
            CDataExpr::PointerClass(class) => {
                self.cdata_call(RuntimeFunction::CdataPointerClass, &[class], span)
            }
            CDataExpr::ClassSize(class) => {
                self.cdata_call(RuntimeFunction::CdataClassSize, &[class], span)
            }
            CDataExpr::NewOf { class, arguments } => self.new_cdata_of(ty, class, arguments, span),
            CDataExpr::ReferenceValue { object, offset } => {
                self.reference_value(object, offset.as_deref(), span)
            }
            CDataExpr::Cast { object, class } => self.ctypes_cast(object, class, span),
            CDataExpr::Address(object) => {
                self.cdata_call(RuntimeFunction::CtypesAddressOf, &[object], span)
            }
            // A callback is an object of its class over the address of its wrapper (FFI-06).
            CDataExpr::Callback(index) => {
                let Type::CData(class) = ty else {
                    unreachable!("a callback has the type of its class's objects")
                };
                let class = self.class_address(class, span);
                let address = self.constant(Constant::Callback(*index), span);
                self.call_runtime(RuntimeFunction::CtypesCallback, vec![class, address], span)
            }
            // A library's name is immortal, and `None` is null (FFI-09).
            CDataExpr::LibraryName(library) => {
                self.cdata_call(RuntimeFunction::CtypesLibraryName, &[library], span)
            }
            CDataExpr::StringBuffer { init, size } => {
                self.string_buffer(init, size.as_deref(), span)
            }
            CDataExpr::Slice { object, bounds } => {
                let item = crate::cdata::item_class(&object.ty).clone();
                let bounds = [0, 1, 2].map(|part| bounds[part].as_deref());
                self.cdata_slice(object, bounds, &item, span)
            }
            _ => unreachable!("`cdata_expression` lowers every other expression"),
        }
    }

    /// Returns the type object of `class`, a class known when the program compiles.
    pub(crate) fn class_value(&mut self, class: &CData, span: Span) -> ValueId {
        let index = self.cdata_classes.intern(class);
        self.constant(Constant::CDataType(index), span)
    }

    /// Calls `function` with each of `operands`, evaluated in order, and returns its result
    /// after releasing them.
    pub(crate) fn cdata_call(
        &mut self,
        function: RuntimeFunction,
        operands: &[&TypedExpr],
        span: Span,
    ) -> Lowered {
        let lowered: Vec<Lowered> = operands.iter().map(|each| self.expression(each)).collect();
        let values = lowered.iter().map(|each| each.value).collect();
        let result = self.call_runtime(function, values, span);
        for each in lowered {
            self.release(each, span);
        }
        result
    }

    /// Returns `T(arguments)` of `class`, a class value the program made as it ran: a new
    /// object, every byte zero, then given its value or its items, as `new_cdata` gives them.
    pub(crate) fn new_cdata_of(
        &mut self,
        ty: &Type,
        class: &TypedExpr,
        arguments: &[TypedExpr],
        span: Span,
    ) -> Lowered {
        let class = self.expression(class);
        let values: Vec<Lowered> = arguments
            .iter()
            .map(|argument| self.expression(argument))
            .collect();
        let object = self.call_runtime(RuntimeFunction::CdataNewOf, vec![class.value], span);
        self.release(class, span);
        self.fill_cdata(ty, &object, values, span);
        object
    }

    /// Returns `byref(object, offset)` as a value.
    pub(crate) fn reference_value(
        &mut self,
        object: &TypedExpr,
        offset: Option<&TypedExpr>,
        span: Span,
    ) -> Lowered {
        let object = self.expression(object);
        let offset = match offset {
            Some(offset) => self.expression(offset),
            None => Self::borrowed(
                self.constant(Constant::Int("0".to_owned()), span),
                TyirType::Int,
            ),
        };
        let result = self.call_runtime(
            RuntimeFunction::CtypesByref,
            vec![object.value, offset.value],
            span,
        );
        self.release(offset, span);
        self.release(object, span);
        result
    }

    /// Returns `cast(object, class)`: the runtime reads the address of a `ctypes` object or
    /// `bytes`, and takes an `int` or `None` as the address itself.
    pub(crate) fn ctypes_cast(
        &mut self,
        object: &TypedExpr,
        class: &TypedExpr,
        span: Span,
    ) -> Lowered {
        let object = self.expression(object);
        let class = self.expression(class);
        let cdata = TyirType::Optional(OptionalBase::Object(TypeId::CDATA));
        let bytes = TyirType::Optional(OptionalBase::Object(TypeId::BYTES));
        let (function, ty) = match object.ty {
            TyirType::CDATA => (RuntimeFunction::CtypesCast, cdata),
            ty if ty == cdata => (RuntimeFunction::CtypesCast, cdata),
            TyirType::BYTES => (RuntimeFunction::CtypesCastBytes, bytes),
            ty if ty == bytes => (RuntimeFunction::CtypesCastBytes, bytes),
            _ => (
                RuntimeFunction::CtypesCastAddress,
                TyirType::Optional(OptionalBase::Int),
            ),
        };
        let held = Self::borrowed(object.value, object.ty);
        let held = if object.ty == TyirType::Bool {
            self.int_of(held, span)
        } else {
            held
        };
        let operand = self.optional_of(held, ty, span);
        let result = self.call_runtime(function, vec![class.value, operand.value], span);
        self.release(class, span);
        self.release(object, span);
        result
    }

    /// Returns `create_string_buffer(init, size)`: of `bytes`, an array that holds them, in
    /// `size` bytes or one more than they have; of an `int`, that many zero bytes, reading no
    /// `size`.
    pub(crate) fn string_buffer(
        &mut self,
        init: &TypedExpr,
        size: Option<&TypedExpr>,
        span: Span,
    ) -> Lowered {
        let init = self.expression(init);
        let size = size.map(|size| self.expression(size));
        let item = self.class_value(&CData::Scalar(CType::Char), span);
        let result = if init.ty == TyirType::BYTES {
            let ty = TyirType::Optional(OptionalBase::Int);
            let given = match &size {
                Some(size) if size.ty == TyirType::Bool => {
                    let number = self.int_of(Self::borrowed(size.value, size.ty), span);
                    self.optional_of(number, ty, span)
                }
                Some(size) => self.optional_of(Self::borrowed(size.value, size.ty), ty, span),
                None => Self::borrowed(self.none_of(ty, span), ty),
            };
            self.call_runtime(
                RuntimeFunction::CtypesStringBuffer,
                vec![item, init.value, given.value],
                span,
            )
        } else {
            let length = self.int_of(Self::borrowed(init.value, init.ty), span);
            self.call_runtime(
                RuntimeFunction::CtypesStringBufferSized,
                vec![item, length.value],
                span,
            )
        };
        if let Some(size) = size {
            self.release(size, span);
        }
        self.release(init, span);
        result
    }

    /// Returns `object[start:stop:step]` of an array or a pointer whose items are of class
    /// `item`: `bytes` of `c_char`, a `str` of `c_wchar`, and a list otherwise.
    pub(crate) fn cdata_slice(
        &mut self,
        object: &TypedExpr,
        bounds: [Option<&TypedExpr>; 3],
        item: &CData,
        span: Span,
    ) -> Lowered {
        let function = match item {
            CData::Scalar(CType::Char) => RuntimeFunction::CdataSliceBytes,
            CData::Scalar(CType::WideChar) => RuntimeFunction::CdataSliceStr,
            _ => RuntimeFunction::CdataSlice,
        };
        self.call_with_slice(function, object, bounds, Vec::new(), span)
    }
}
