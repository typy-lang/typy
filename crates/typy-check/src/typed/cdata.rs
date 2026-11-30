//! What a program does with a `ctypes` object after checking: makes one, reads and writes
//! its value and items, and passes it to a C function (FFI-03, ADR-0048).

use super::expression::TypedExpr;

/// An expression that makes or reads a `ctypes` object. One that makes an object has the
/// object's class as its type.
#[derive(Clone, Debug, PartialEq)]
pub enum CDataExpr {
    /// A class as a value, such as `ctypes.c_int`: its type object.
    Class,
    /// A function of `ctypes`, `CDLL` or `cdll` as a value: its immortal object (FFI-10).
    Function(crate::ctypes::CtypesFunction),
    /// `T(arguments)`: a new object of class `T`, whose bytes start at zero; a scalar is then
    /// given its one argument, and an array its items in order, each of a type the value or
    /// the item takes.
    New(Vec<TypedExpr>),
    /// `S(arguments)` of a structure class: a new object, every byte zero, then each field
    /// given, by its position, assigned the value given for it, in the order they are given.
    NewStructure(Vec<(usize, TypedExpr)>),
    /// `S(arguments)` through a class value that may hold a class derived from `S`: as
    /// `NewStructure`, of the class the value holds (FFI-11).
    NewStructureOf {
        /// The class value.
        class: Box<TypedExpr>,
        /// The fields given, by their positions.
        fields: Vec<(usize, TypedExpr)>,
    },
    /// `super().__init__(arguments)` in a method of a structure class with no `__init__` above
    /// it: each field given assigned its value, in the order they are given (FFI-11).
    InitFields {
        /// The object.
        object: Box<TypedExpr>,
        /// The fields given, by their positions.
        fields: Vec<(usize, TypedExpr)>,
    },
    /// `object.name` of a structure: the value of a scalar field, or a new object over the
    /// field's memory.
    Field {
        /// The structure.
        object: Box<TypedExpr>,
        /// The field's position.
        field: usize,
    },
    /// `ctypes.pointer(target)`, or `POINTER(T)(target)`: a new pointer to the object, which
    /// it keeps alive.
    Pointer(Box<TypedExpr>),
    /// `object.value` of a scalar.
    Value(Box<TypedExpr>),
    /// `pointer.contents`: a new object over the memory the pointer holds.
    Contents(Box<TypedExpr>),
    /// `object[index]` of a pointer or an array: the value of a scalar item.
    Item {
        /// The pointer or the array.
        object: Box<TypedExpr>,
        /// The position, counted from the end when negative for an array.
        index: Box<TypedExpr>,
    },
    /// `len(array)`.
    Length(Box<TypedExpr>),
    /// `ctypes.sizeof(object)`; the size of a class is a constant.
    Size(Box<TypedExpr>),
    /// `ctypes.byref(object)` as a C function's argument: the object's address.
    Reference(Box<TypedExpr>),
    /// The `value`, or with `raw` the `raw`, of an array of `c_char`, as `bytes`, or the
    /// `value` of an array of `c_wchar`, as a `str` (FFI-10).
    Text {
        /// The array.
        object: Box<TypedExpr>,
        /// Whether it is `raw`: every byte, not those up to the first zero one.
        raw: bool,
    },
    /// `T * length` of a class the program makes when it runs, since the length or the class
    /// `T` is known only then (FFI-10).
    ArrayClass {
        /// The class of the items.
        class: Box<TypedExpr>,
        /// The number of items.
        length: Box<TypedExpr>,
    },
    /// `POINTER(T)` of a class `T` the program makes when it runs.
    PointerClass(Box<TypedExpr>),
    /// `T(arguments)` of a class the program makes when it runs: as `New`, with the class
    /// read from the value.
    NewOf {
        /// The class.
        class: Box<TypedExpr>,
        /// The value of a scalar, the items of an array or the target of a pointer.
        arguments: Vec<TypedExpr>,
    },
    /// `ctypes.sizeof(T)` of a class the program makes when it runs.
    ClassSize(Box<TypedExpr>),
    /// `ctypes.byref(object, offset)` as a value: a `CArgObject` holding the address of the
    /// object's buffer, moved on `offset` bytes, which keeps the object alive.
    ReferenceValue {
        /// The object.
        object: Box<TypedExpr>,
        /// The offset in bytes, or `None` for 0.
        offset: Option<Box<TypedExpr>>,
    },
    /// `ctypes.cast(object, T)`: a new object of the pointer class `T`, `c_void_p`, `c_char_p`
    /// or `c_wchar_p`, holding the address `object` stands for, which keeps it alive.
    Cast {
        /// A `ctypes` object, `bytes`, an `int` or `None`.
        object: Box<TypedExpr>,
        /// The class.
        class: Box<TypedExpr>,
    },
    /// `ctypes.addressof(object)`: the address of the object's buffer.
    Address(Box<TypedExpr>),
    /// `library._name`: the name a library's declaration gives, or `None` (FFI-09).
    LibraryName(Box<TypedExpr>),
    /// `Prototype(function)`: a function pointer object that holds the address of the
    /// wrapper of the callback at this index of `TypedProgram::foreign_callbacks` (FFI-06).
    Callback(u32),
    /// `ctypes.create_string_buffer(init, size)`: a new array of `c_char`, of `size` zero
    /// bytes for an `int` `init`, or holding the bytes of `init`, in `size` bytes or one more
    /// than `init` has.
    StringBuffer {
        /// `bytes` or an `int`.
        init: Box<TypedExpr>,
        /// The size given with `bytes`, an `int` or `None`.
        size: Option<Box<TypedExpr>>,
    },
    /// `object[start:stop:step]` of an array or a pointer: `bytes` of `c_char` items, a `str`
    /// of `c_wchar` items, and a list of the values of any other items.
    Slice {
        /// The array or the pointer.
        object: Box<TypedExpr>,
        /// The start, the stop and the step, each `None` when not written.
        bounds: [Option<Box<TypedExpr>>; 3],
    },
}

impl CDataExpr {
    /// Returns every expression it holds, in the order they are evaluated.
    #[must_use]
    pub fn expressions(&self) -> Vec<&TypedExpr> {
        match self {
            Self::Class | Self::Function(_) | Self::Callback(_) => Vec::new(),
            Self::New(arguments) => arguments.iter().collect(),
            Self::NewOf { class, arguments } => std::iter::once(class.as_ref())
                .chain(arguments.iter())
                .collect(),
            Self::NewStructure(fields) => fields.iter().map(|(_, value)| value).collect(),
            Self::NewStructureOf {
                class: object,
                fields,
            }
            | Self::InitFields { object, fields } => std::iter::once(object.as_ref())
                .chain(fields.iter().map(|(_, value)| value))
                .collect(),
            Self::Field { object, .. }
            | Self::Pointer(object)
            | Self::Value(object)
            | Self::Contents(object)
            | Self::Length(object)
            | Self::Size(object)
            | Self::Reference(object)
            | Self::Text { object, .. }
            | Self::PointerClass(object)
            | Self::ClassSize(object)
            | Self::Address(object)
            | Self::LibraryName(object) => vec![object],
            Self::Item { object, index } => vec![object, index],
            Self::ArrayClass { class, length } => vec![class, length],
            Self::Cast { object, class } => vec![object, class],
            Self::ReferenceValue {
                object,
                offset: second,
            }
            | Self::StringBuffer {
                init: object,
                size: second,
            } => std::iter::once(object.as_ref())
                .chain(second.as_deref())
                .collect(),
            Self::Slice { object, bounds } => std::iter::once(object.as_ref())
                .chain(bounds.iter().flatten().map(AsRef::as_ref))
                .collect(),
        }
    }
}

/// The part of a `ctypes` object an assignment writes.
#[derive(Clone, Debug, PartialEq)]
pub enum CDataPlace {
    /// `object.value` of a scalar.
    Value,
    /// `object[index]` of a pointer or an array.
    Item(Box<TypedExpr>),
    /// `object.name` of a structure, by the field's position.
    Field(usize),
    /// The `value`, or with `raw` the `raw`, of an array of `c_char` or `c_wchar` (FFI-10).
    Text {
        /// Whether it is `raw`.
        raw: bool,
    },
    /// `pointer.contents`: the pointer is pointed at the object assigned, of any `ctypes`
    /// class, as CPython takes it (FFI-10).
    Contents,
}
