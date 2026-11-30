//! The static types: the scalars of 0.1, and from 0.2 the types built from other types.

use std::fmt;
use std::sync::Arc;

use crate::class_type::InstanceClass;
use crate::exception::{BuiltinException, ExceptionClass};

/// The static type of a value (TYP-11). Types built from others, such as a tuple, hold their
/// parts, and two types are equal when their structure is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// `int`, without a size limit (DAT-01).
    Int,
    /// `float`, an IEEE 754 double (DAT-02).
    Float,
    /// `bool` (DAT-03).
    Bool,
    /// `str` (DAT-05).
    Str,
    /// `bytes`, an immutable sequence of integers from 0 to 255 (DAT-06).
    Bytes,
    /// `bytearray`, a mutable sequence of integers from 0 to 255 (LIB-28, ADR-0108).
    Bytearray,
    /// The type of `None` (DAT-04).
    NoneType,
    /// `tuple[A, B, ...]`: a fixed number of items, each with its own type (DAT-08).
    Tuple(Vec<Type>),
    /// `list[T]`: a mutable sequence shared by every name bound to it (DAT-07).
    List(Box<Type>),
    /// `tuple[T, ...]`: an immutable sequence of any number of items of one type (DAT-14).
    TupleOf(Box<Type>),
    /// `set[T]`: a mutable set of hashable items, shared by every name bound to it (DAT-10).
    Set(Box<Type>),
    /// `dict[K, V]`: a mutable mapping of hashable keys to values, in insertion order, shared by
    /// every name bound to it (DAT-09).
    Dict(Box<Type>, Box<Type>),
    /// A view of a dict's keys, values or items, which reads the dict as it changes (DAT-09).
    DictView(View, Box<Type>, Box<Type>),
    /// `T | None`: a value of `T`, or `None` (TYP-06, ADR-0011). `T` is never `None` or
    /// optional itself; `optional` builds the type and keeps that rule.
    Optional(Box<Type>),
    /// `A | B | ...`: a value of one of two or more types other than `None`, in the normal
    /// form `Type::union` builds (TYP-14, ADR-0027).
    Union(Vec<Type>),
    /// A type parameter of a generic function, as its body is checked: an opaque type that
    /// offers what its bound offers, and which no copy of the body holds (GEN-01, ADR-0023).
    /// A `*Ts` stands for the items it is among, as in `tuple[int, *Ts]`, and a `**P` for the
    /// parameters of a `Callable[P, R]` or of `*args: P.args, **kwargs: P.kwargs` (GEN-06).
    Parameter(Arc<crate::generic::TypeParameter>),
    /// The parameters a `**P` stands for in a copy: its type argument (GEN-06, ADR-0131).
    Parameters(Vec<crate::callable_signature::CallableParameter>),
    /// A function value whose parameters keep their names, kinds and defaults, as a
    /// `Callable[P, R]` does for the parameters `P` stands for (GEN-06, ADR-0131).
    SignedCallable {
        /// The parameters, in order, boxed so a `Type` stays as small as a `Callable`.
        parameters: Box<[crate::callable_signature::CallableParameter]>,
        /// The result type.
        returns: Box<Type>,
    },
    /// An instance of a class of the program, or of a class derived from it (CLS-01, CLS-04).
    Instance(Arc<InstanceClass>),
    /// An exception of a class (ADR-0013).
    Exception(ExceptionClass),
    /// An iterator that `iter()` makes, of the type of its items (ADR-0014).
    Iterator(Box<Type>),
    /// `Generator[Y, S, R]`: a generator object that yields `Y`, is sent `S` and returns
    /// `R`, which is an `Iterator[Y]` (FUN-07, ADR-0063).
    Generator {
        /// What each `yield` gives.
        yields: Box<Type>,
        /// What `send` passes, which a `yield` assigned to a target gives.
        sends: Box<Type>,
        /// What a `return` gives, the value of `StopIteration`.
        returns: Box<Type>,
    },
    /// `Iterable[T]`: any built-in iterable or iterator of items of type `T`, held as the
    /// object itself, which a loop or `iter()` reads through an iterator (TYP-15).
    Iterable(Box<Type>),
    /// `types.ModuleType`: a module whose attributes are not known when the program is
    /// checked (MOD-10, ADR-0015).
    AnyModule,
    /// The traceback `__exit__` receives, which holds no frames in TyPy (CST-10).
    Traceback,
    /// A text file, `_io.TextIOWrapper`: `sys.stdout`, `sys.stderr` and the files `open`
    /// gives (LIB-04).
    TextFile,
    /// A binary file `open` gives, of the class CPython makes for its mode and buffering
    /// (LIB-14).
    BinaryFile(BinaryKind),
    /// A file `open` gives for a file descriptor, whose `name` is that `int`: a text file, or
    /// a binary one of this class (LIB-14).
    DescriptorFile(Option<BinaryKind>),
    /// `Callable[[A, ...], R]`: a function of the program, a nested function, a `lambda` or
    /// a method, held as a function object, called with an argument of each parameter type
    /// and returning `R` (FUN-05, ADR-0060).
    Callable {
        /// The parameter types, each passed by position.
        parameters: Vec<Type>,
        /// The result type, `None` for a function that returns nothing.
        returns: Box<Type>,
    },
    /// `range` held as a value: a sequence of `int` (DAT-17).
    Range,
    /// A `slice`, of bounds that are each an `int` or `None` (CLS-23).
    Slice,
    /// A `typing.TypeAliasType`, the value a `type` statement binds (SMT-12), which every
    /// oracle from the Python floor `3.N` writes alike, `N` being the number held: an alias a
    /// function or a class defines is written with its qualified name only from 3.15
    /// (TYP-18).
    TypeAlias(u8),
    /// `sys.version_info` held as a value, whose items are those of CPython 3.15.0 (LIB-16).
    VersionInfo,
    /// The type of `NotImplemented`, which an operator or comparison method returns to give
    /// way to the other operand's reflected method (CLS-21).
    NotImplemented,
    /// The module object of the module of this qualified name, whose attributes are known
    /// when the program is checked (MOD-10, ADR-0015).
    Module(String),
    /// A C library a `ctypes` declaration loads, by its index in the program's libraries, or
    /// any library for `None`, which `ctypes.CDLL` names: an immortal object, through which a
    /// program calls the functions its declarations declare (FFI-01, FFI-09, ADR-0164).
    ForeignLibrary(Option<u32>),
    /// A `ctypes` object: a scalar, a pointer or an array over a C buffer (FFI-03,
    /// ADR-0048).
    CData(crate::ctypes::CData),
    /// A `ctypes` class as a value, such as `ctypes.c_int` or `ctypes.c_int * 3`, held as its
    /// type object, whose objects' type it is (FFI-03, FFI-10).
    CDataClass(crate::ctypes::CData),
    /// A function of `ctypes`, or `ctypes.CDLL` or `ctypes.cdll`, as a value: an immortal
    /// object, and a call through the value is checked as the function's own (FFI-10).
    CtypesFunction(crate::ctypes::CtypesFunction),
    /// What `ctypes.byref(object)` gives as a value, CPython's `CArgObject`: the address of an
    /// object of this class, which a C function takes as a pointer (FFI-10).
    CtypesReference(Box<crate::ctypes::CData>),
    /// A type object, of the type it stands for, or of any type when that is known only
    /// when the program runs, as for `type(x)` of an optional `x` (CLS-12).
    TypeObject(Option<Box<TypeObjectOf>>),
    /// A declared abstract collection, such as `Sequence[int]`, held as the built-in types it
    /// stands for, which an expression's type is in its place (LIB-20, ADR-0086).
    Abstract(Box<crate::abstract_type::AbstractType>),
    /// One constant of `typing.Literal`, such as `Literal['r']`, held as a value of its base
    /// type, which an expression's type is in its place (TYP-28, ADR-0110).
    Literal(Box<crate::literal_type::LiteralValue>),
    /// `typing.Self` of the class whose instances are of the type held, in a method's
    /// parameters and result; a value of it is held as one of those instances, which an
    /// expression's type is in its place (TYP-30, ADR-0113).
    SelfType(Box<Type>),
    /// `TypeGuard[T]` or `TypeIs[T]` as a function's result, a `bool` whose call narrows its
    /// first argument where it is tested; an expression's type is `bool` in its place
    /// (TYP-31, ADR-0114).
    Guard(Box<crate::guard_type::GuardType>),
    /// A value of a class derived from `typing.TypedDict`: a dict whose keys the class names,
    /// each with its own type, held as a `dict[str, Any]` (TYP-32, ADR-0157).
    TypedDict(Arc<crate::typed_dict_type::TypedDictClass>),
    /// `object`: a value of any type, held as an object whose header says what it is, a value
    /// held by value boxed, and narrowed before any operation `object` does not define
    /// (TYP-23, ADR-0090).
    Object,
    /// `typing.Any`: a value of any type, held as an `object` is, which converts to a
    /// declared type through a check and whose other operations bind to the value's type
    /// when the program runs (TYP-25, ADR-0125).
    Any,
    /// A typing value, such as `list[int]` or `int | None` read as a value, which every
    /// oracle from the Python floor `3.N` writes alike, `N` being the number held (TYP-18,
    /// ADR-0087).
    Typing(u8),
    /// The type of an expression that already has a diagnostic; every check accepts it, so one cause gives one error (DIA-04).
    Error,
}

/// The type a type object stands for (CLS-12). Each is one type object of the program, so
/// two type objects of one `TypeObjectOf` are the same object.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TypeObjectOf {
    /// `int`.
    Int,
    /// `float`.
    Float,
    /// `bool`.
    Bool,
    /// `str`.
    Str,
    /// `bytes`.
    Bytes,
    /// `bytearray`.
    Bytearray,
    /// The type of `None`, `NoneType`.
    NoneType,
    /// `list`, whatever its items.
    List,
    /// `tuple`, of a fixed or any number of items.
    Tuple,
    /// `set`.
    Set,
    /// `dict`.
    Dict,
    /// The type of one kind of view of a dict.
    View(View),
    /// `object`, the root of every type.
    Object,
    /// `type`, the type of every type object.
    Type,
    /// `slice` (CLS-23).
    Slice,
    /// `range`.
    Range,
    /// A class of the program, with its name.
    Instance(crate::typed::ClassId, String),
    /// An exception class.
    Exception(ExceptionClass),
    /// `collections.abc.Iterable` or `Iterator`, as the class of an `isinstance` test, with
    /// the classes of the program that define the methods it asks for (TYP-17).
    Abstract {
        /// Which abstract class.
        kind: AbstractClass,
        /// The classes that define the methods themselves, each with its bases; their
        /// subclasses inherit the methods.
        implementers: Vec<(crate::typed::ClassId, Vec<crate::typed::ClassId>)>,
    },
}

/// An abstract class of `collections.abc` that `isinstance` tests by the methods a class
/// defines, as CPython's `__subclasshook__` does (TYP-17).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AbstractClass {
    /// `Iterable`: a class with `__iter__`.
    Iterable,
    /// `Iterator`: a class with `__iter__` and `__next__`.
    Iterator,
    /// `Generator`: a class with `__iter__`, `__next__`, `send`, `throw` and `close`, as
    /// CPython's `__subclasshook__` reads it (TYP-21).
    Generator,
    /// `Container`: a class with `__contains__` (LIB-20).
    Container,
    /// `Collection`: a class with `__len__`, `__iter__` and `__contains__` (LIB-20).
    Collection,
    /// `Reversible`: a class with `__reversed__` and `__iter__` (LIB-20).
    Reversible,
}

impl TypeObjectOf {
    /// Returns true when this class is `base` or derives from it: a class of the program from
    /// a base, an exception class from a base, and `bool` from `int` (CLS-18).
    #[must_use]
    pub fn derives_from(&self, base: &Self) -> bool {
        match (self, base) {
            (Self::Instance(own, _), Self::Instance(base, _)) => {
                crate::class_bases::derives(*own, *base)
            }
            (Self::Exception(own), Self::Exception(base)) => own.derives_from(base),
            (Self::Bool, Self::Int) | (_, Self::Object) => true,
            _ => self == base,
        }
    }

    /// Returns the type of type objects of `of`, any type object when it is `None`.
    #[must_use]
    pub fn type_of(of: Option<Self>) -> Type {
        Type::TypeObject(of.map(Box::new))
    }

    /// Returns the type object of the values of `ty`, or `None` when it depends on the value,
    /// as it does for an optional type.
    #[must_use]
    pub fn of(ty: &Type) -> Option<Self> {
        Some(match ty {
            Type::Abstract(collection) => return Self::of(&collection.members),
            Type::Literal(value) => return Self::of(&value.base()),
            Type::SelfType(own) => return Self::of(own),
            Type::Int => Self::Int,
            Type::Float => Self::Float,
            Type::Bool | Type::Guard(_) => Self::Bool,
            Type::Str => Self::Str,
            Type::Bytes => Self::Bytes,
            Type::Bytearray => Self::Bytearray,
            Type::NoneType => Self::NoneType,
            Type::List(_) => Self::List,
            Type::Tuple(_) | Type::TupleOf(_) => Self::Tuple,
            Type::Set(_) => Self::Set,
            // A `TypedDict` value is a dict (TYP-32).
            Type::Dict(..) | Type::TypedDict(_) => Self::Dict,
            Type::DictView(view, ..) => Self::View(*view),
            // A copy of a generic class answers as the generic class (ADR-0028).
            Type::Instance(class) => match &class.generic {
                Some((root, _)) => Self::Instance(
                    *root,
                    class.name.split('[').next().unwrap_or_default().to_owned(),
                ),
                None => Self::Instance(class.id, class.name.clone()),
            },
            Type::TypeObject(_) => Self::Type,
            Type::Range => Self::Range,
            Type::Slice => Self::Slice,
            // An exception's class may derive from its static class, so it is read from the
            // exception when the program runs.
            // A `Callable` holds a function or a bound method, which differ in their class.
            Type::Exception(_)
            | Type::Callable { .. }
            | Type::SignedCallable { .. }
            | Type::Parameters(_)
            | Type::Iterator(_)
            | Type::Generator { .. }
            | Type::Iterable(_)
            | Type::AnyModule
            | Type::TextFile
            | Type::BinaryFile(_)
            | Type::DescriptorFile(_)
            | Type::Traceback
            | Type::Module(_)
            | Type::ForeignLibrary(_)
            | Type::CData(_)
            | Type::CDataClass(_)
            | Type::CtypesFunction(_)
            | Type::CtypesReference(_)
            | Type::TypeAlias(_)
            | Type::VersionInfo
            | Type::NotImplemented
            | Type::Optional(_)
            | Type::Union(_)
            | Type::Object
            | Type::Any
            | Type::Typing(_)
            | Type::Parameter(_)
            | Type::Error => {
                return None;
            }
        })
    }

    /// Returns the type object a built-in name gives as a value, such as `int`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "int" => Self::Int,
            "float" => Self::Float,
            "bool" => Self::Bool,
            "str" => Self::Str,
            "bytes" => Self::Bytes,
            "bytearray" => Self::Bytearray,
            "list" => Self::List,
            "tuple" => Self::Tuple,
            "set" => Self::Set,
            "dict" => Self::Dict,
            "object" => Self::Object,
            "type" => Self::Type,
            "range" => Self::Range,
            "slice" => Self::Slice,
            _ => Self::Exception(ExceptionClass::Builtin(BuiltinException::named(name)?)),
        })
    }

    /// Returns the type's `__name__`.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Int => "int",
            Self::Float => "float",
            Self::Bool => "bool",
            Self::Str => "str",
            Self::Bytes => "bytes",
            Self::Bytearray => "bytearray",
            Self::NoneType => "NoneType",
            Self::List => "list",
            Self::Tuple => "tuple",
            Self::Set => "set",
            Self::Dict => "dict",
            Self::View(view) => view.name(),
            Self::Object => "object",
            Self::Type => "type",
            Self::Range => "range",
            Self::Slice => "slice",
            Self::Instance(_, name) => name,
            Self::Exception(class) => class.name(),
            Self::Abstract {
                kind: AbstractClass::Iterable,
                ..
            } => "Iterable",
            Self::Abstract {
                kind: AbstractClass::Iterator,
                ..
            } => "Iterator",
            Self::Abstract {
                kind: AbstractClass::Generator,
                ..
            } => "Generator",
            Self::Abstract {
                kind: AbstractClass::Container,
                ..
            } => "Container",
            Self::Abstract {
                kind: AbstractClass::Collection,
                ..
            } => "Collection",
            Self::Abstract {
                kind: AbstractClass::Reversible,
                ..
            } => "Reversible",
        }
    }
}

/// The class of a binary file, which its mode and buffering decide (LIB-14).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinaryKind {
    /// `_io.BufferedReader`: a mode that only reads.
    Reader,
    /// `_io.BufferedWriter`: a mode that only writes.
    Writer,
    /// `_io.BufferedRandom`: a mode with `+`.
    Random,
    /// `_io.FileIO`: any binary mode with `buffering=0`.
    Raw,
}

impl BinaryKind {
    /// Returns the name of CPython's class.
    #[must_use]
    pub const fn class_name(self) -> &'static str {
        match self {
            Self::Reader => "BufferedReader",
            Self::Writer => "BufferedWriter",
            Self::Random => "BufferedRandom",
            Self::Raw => "FileIO",
        }
    }
}

/// What a view of a dict shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    /// `dict.keys()`.
    Keys,
    /// `dict.values()`.
    Values,
    /// `dict.items()`.
    Items,
}

impl View {
    /// Returns the name CPython gives the view's type.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Keys => "dict_keys",
            Self::Values => "dict_values",
            Self::Items => "dict_items",
        }
    }

    /// Returns the code the runtime takes for the view: 0, 1 or 2.
    #[must_use]
    pub const fn code(self) -> i64 {
        match self {
            Self::Keys => 0,
            Self::Values => 1,
            Self::Items => 2,
        }
    }

    /// Returns the type of what the view of a dict of `key` and `value` gives.
    #[must_use]
    pub fn item(self, key: &Type, value: &Type) -> Type {
        match self {
            Self::Keys => key.clone(),
            Self::Values => value.clone(),
            Self::Items => Type::Tuple(vec![key.clone(), value.clone()]),
        }
    }
}

impl Type {
    /// Returns the type of the instances of a class, shared so a type stays small.
    #[must_use]
    pub fn instance(class: InstanceClass) -> Self {
        Self::Instance(Arc::new(class))
    }

    /// Returns `T | None`: `None` for `None`, and `T | None` itself for an optional `T`, as
    /// Python's typing joins them.
    #[must_use]
    pub fn optional(inner: Self) -> Self {
        match inner {
            // `object` holds `None` already.
            Self::NoneType | Self::Optional(_) | Self::Error | Self::Object | Self::Any => inner,
            other => Self::Optional(Box::new(other)),
        }
    }

    /// Returns the type a value of this type has when it is not `None`: `T` for `T | None`,
    /// and any other type as it is.
    #[must_use]
    pub fn without_none(&self) -> Self {
        match self {
            Self::Optional(inner) => (**inner).clone(),
            other => other.clone(),
        }
    }

    /// Returns true for `int`, `float` and `bool`, which arithmetic takes (DAT-19).
    #[must_use]
    pub const fn is_numeric_or_bool(&self) -> bool {
        matches!(self, Self::Int | Self::Float | Self::Bool)
    }

    /// Returns true for `object` and `Any`, the open types, whose values are held as objects
    /// whose header says what they are (TYP-23, TYP-25).
    #[must_use]
    pub const fn is_open(&self) -> bool {
        matches!(self, Self::Object | Self::Any)
    }

    /// Returns true for a declared type that reads only the items of a value it holds, by
    /// iterating over it, counting them or testing one: an iterable, a collection, a container
    /// or a reversible (CLS-49).
    #[must_use]
    pub fn reads_only_items(&self) -> bool {
        match self {
            Self::Iterable(_) => true,
            Self::Abstract(declared) => matches!(
                declared.collection,
                crate::abstract_type::AbstractCollection::Collection
                    | crate::abstract_type::AbstractCollection::Container
                    | crate::abstract_type::AbstractCollection::Reversible
            ),
            _ => false,
        }
    }

    /// Returns true for `dict[Any, Any]`, the dict `Any` pairs are taken into (TYP-25).
    #[must_use]
    pub fn is_open_dict(&self) -> bool {
        matches!(self, Self::Dict(key, value) if **key == Self::Any && **value == Self::Any)
    }

    /// Returns true when a value held as `Any` converts to this type through a test of the
    /// value's class, as a cast is tested (ADR-0091): a type each of whose members a class
    /// decides, also with `None`.
    #[must_use]
    pub fn is_decided_by_class(&self) -> bool {
        let members = match self {
            Self::Optional(inner) => inner.members(),
            other => other.members(),
        };
        members.iter().all(|member| {
            matches!(
                member,
                Self::Int
                    | Self::Float
                    | Self::Bool
                    | Self::Str
                    | Self::Bytes
                    | Self::Range
                    | Self::Slice
                    | Self::NoneType
                    | Self::Instance(_)
                    | Self::Exception(_)
            )
        })
    }

    /// The floor a typing value's type names when every oracle from the program's floor writes
    /// it alike (TYP-18).
    pub const TYPING_ALIKE: u8 = 12;

    /// Returns true when a value of this type may be stored where `target` is declared: a
    /// value of the same type, `None` or a `T` where `T | None` is declared, which the checker
    /// wraps (TYP-03, TYP-06, TYP-09).
    #[must_use]
    pub fn is_assignable_to(&self, target: &Self) -> bool {
        match (self, target) {
            // A typing value an oracle from the program's floor writes otherwise is no
            // `object`, which a program may write anywhere (TYP-18).
            (Self::Typing(floor) | Self::TypeAlias(floor), Self::Object | Self::Any) => {
                *floor == Self::TYPING_ALIKE
            }
            // An `object`, and an `Any`, holds any value (TYP-23, TYP-25), and `ctypes.CDLL`
            // any library (FFI-09).
            (_, Self::Object | Self::Any | Self::Error)
            | (Self::Error, _)
            | (Self::NoneType, Self::Optional(_))
            | (Self::Module(_), Self::AnyModule)
            | (Self::ForeignLibrary(_), Self::ForeignLibrary(None))
            | (Self::TypeObject(_), Self::TypeObject(None)) => true,
            // An `Any` value converts to a type a test of its class decides, through the test
            // (TYP-25, ADR-0125).
            (Self::Any, _) => target.is_decided_by_class(),
            // A `TypedDict` value is one of its class or of a class it derives from, and a
            // dict of `Any` values where a mapping is declared (TYP-32).
            (Self::TypedDict(own), Self::TypedDict(other)) => own.derives_from(other),
            (Self::TypedDict(_), Self::Abstract(_)) => {
                Self::typed_dict_held().is_assignable_to(target)
            }
            // A declared abstract collection takes each built-in collection it holds, and
            // one that only reads its items a collection of a derived class's instances
            // (LIB-20, ADR-0086).
            (Self::Abstract(own), Self::Abstract(other)) => {
                own == other || other.takes(&own.members)
            }
            (_, Self::Abstract(collection)) => collection.takes(self),
            // A value of a literal type is a value of its base type; a value meets a declared
            // literal type where the checker tests it, since an expression's type is never a
            // literal (TYP-28, ADR-0110).
            (Self::Literal(own), Self::Literal(other)) => own == other,
            (Self::Literal(own), _) => own.base().is_assignable_to(target),
            (_, Self::Literal(other)) => self.is_assignable_to(&other.base()),
            // A value of `Self` is an instance of the method's class; a value meets a
            // declared `Self` where the checker tests it (TYP-30, ADR-0113).
            (Self::SelfType(own), Self::SelfType(other)) => own.is_assignable_to(other),
            // A guard's value is a `bool` (TYP-31).
            (Self::Guard(own), Self::Guard(other)) => own == other,
            (Self::Guard(_), _) => Self::Bool.is_assignable_to(target),
            (_, Self::Guard(_)) => self.is_assignable_to(&Self::Bool),
            (Self::SelfType(own), _) => own.is_assignable_to(target),
            (_, Self::SelfType(other)) => self.is_assignable_to(other),
            // A typing value written alike from an older floor may stand where one written
            // alike only from a newer floor is held (TYP-18).
            (Self::Typing(own), Self::Typing(target))
            | (Self::TypeAlias(own), Self::TypeAlias(target)) => own <= target,
            (Self::Abstract(own), _) => own.members.is_assignable_to(target),
            // A class is held where a base's class is: a `type[C]` holds `C` or a class
            // derived from it (CLS-18, ADR-0084).
            (Self::TypeObject(Some(own)), Self::TypeObject(Some(base))) => own.derives_from(base),
            // An exception of a class is one of each of its bases (EXC-01), and so is an
            // instance (CLS-04).
            (Self::Exception(class), Self::Exception(base)) => class.derives_from(base),
            (Self::Instance(class), Self::Instance(base)) => class.derives_from(base),
            // A tuple is never changed, so a class is held where `type` is, as the same
            // object, item by item (CLS-12).
            (Self::Tuple(items), Self::Tuple(others))
                if items.len() == others.len()
                    && items.iter().zip(others).all(|(item, other)| {
                        item.matches(other)
                            || matches!(
                                (item, other),
                                (Self::TypeObject(_), Self::TypeObject(None))
                            )
                    }) =>
            {
                true
            }
            // A tuple is never changed, so one of instances of a class is held where one of
            // a base's instances is, as the same objects (CLS-04).
            (Self::TupleOf(own), Self::TupleOf(base))
                if matches!((own.as_ref(), base.as_ref()),
                    (Self::Instance(class), Self::Instance(of)) if class.derives_from(of)) =>
            {
                true
            }
            // An instance of a class derived from `dict` or `list` is held where the built-in
            // is, but one of a class that defines a method of it again only where its items
            // alone are read (CLS-48, CLS-49).
            (Self::Instance(class), _)
                if class.builtin.as_deref().is_some_and(|built_in| {
                    built_in.is_assignable_to(target)
                        && (class.held_built_in().is_some() || target.reads_only_items())
                }) =>
            {
                true
            }
            // A value of a built-in type is held as a protocol it satisfies (GEN-17).
            (_, Self::Instance(base))
                if base.protocol && crate::protocol_fits::builtin_fits(self, base.id) =>
            {
                true
            }
            // A bounded type parameter is held where its bound is (GEN-02), and any type
            // parameter where an optional or a union of it is.
            (Self::Parameter(parameter), _) if *self != *target => {
                parameter
                    .bound
                    .as_ref()
                    .is_some_and(|bound| bound.is_assignable_to(target))
                    || match target {
                        Self::Optional(inner) => self.is_assignable_to(inner),
                        Self::Union(members) => {
                            members.iter().any(|member| self.is_assignable_to(member))
                        }
                        _ => false,
                    }
            }
            // A union is held where each of its members is, and a member where its union is
            // (TYP-14).
            (Self::Union(members), _) => {
                members.iter().all(|member| member.is_assignable_to(target))
            }
            (_, Self::Union(members)) if !matches!(self, Self::Optional(_)) => {
                members.iter().any(|member| self.is_assignable_to(member))
            }
            (Self::Optional(_), _) => self.matches(target) || self.is_upcast_to(target),
            (_, Self::Optional(inner)) => self.is_assignable_to(inner),
            (
                Self::Callable { .. } | Self::SignedCallable { .. },
                Self::Callable { .. } | Self::SignedCallable { .. },
            ) => self.fits_callable(target),
            // A generator is an iterator of what it yields, held as the same object.
            (Self::Generator { yields, .. }, Self::Iterator(item)) => yields.matches(item),
            // So is an instance of an iterator class, whose item passes as it is (TYP-20).
            (Self::Instance(class), Self::Iterator(item)) => matches!(
                crate::iterator_fits::iteration(class.id),
                Some(crate::iterator_fits::Iteration::Iterator(own)) if own.matches(item)
            ),
            (_, Self::Iterable(item)) => self.iterable_item().is_some_and(|own| own.matches(item)),
            _ => self.matches(target),
        }
    }

    /// Returns true when a value of this type is an instance, or an optional one, of a class
    /// that derives from the class of `target`, which is of the same kind (CLS-04).
    #[must_use]
    pub fn is_upcast_to(&self, target: &Self) -> bool {
        match (self, target) {
            // Any other value becomes an `object` or an `Any`, boxed when it is held by value
            // (TYP-23, TYP-25).
            (_, Self::Object | Self::Any) => {
                !matches!(self, Self::Object | Self::Any | Self::Error)
                    && self.is_assignable_to(target)
            }
            (Self::Instance(class), Self::Instance(base)) => class.derives_from(base),
            // A library is held where any library is, as the same object (FFI-09).
            (Self::ForeignLibrary(Some(_)), Self::ForeignLibrary(None)) => true,
            // An object of a structure class is held where its base is, as the same object
            // (FFI-11).
            // A structure class is held where its base class is too (FFI-11).
            (
                Self::CData(crate::ctypes::CData::Structure(class)),
                Self::CData(crate::ctypes::CData::Structure(base)),
            )
            | (
                Self::CDataClass(crate::ctypes::CData::Structure(class)),
                Self::CDataClass(crate::ctypes::CData::Structure(base)),
            ) => class != base && class.derives_from(base),
            // A value of a built-in type becomes a protocol it satisfies as an object (GEN-17).
            (_, Self::Instance(base))
                if base.protocol && crate::protocol_fits::builtin_fits(self, base.id) =>
            {
                true
            }
            (Self::Optional(inner), Self::Optional(base)) => inner.is_upcast_to(base),
            // A function value is held where a `Callable` it fits is, as the same object.
            (Self::Callable { .. }, Self::Callable { .. }) => {
                !self.matches(target) && self.fits_callable(target)
            }
            (Self::Generator { yields, .. }, Self::Iterator(item)) => yields.matches(item),
            (Self::Parameter(_), _) => *self != *target && self.is_assignable_to(target),
            // A union with `None` is an optional of the other members, so a union target
            // never holds `None`.
            (Self::Optional(_), Self::Union(_)) => false,
            // A value becomes a union, or a wider one, or the class every member derives
            // from, as the object it is (TYP-14).
            // An optional target is converted as an optional is: its base, then wrapped.
            (Self::Union(_), _) | (_, Self::Union(_)) if !matches!(target, Self::Optional(_)) => {
                !self.matches(target) && self.is_assignable_to(target)
            }
            _ => false,
        }
    }

    /// Returns true when the two types are the same, item by item, an error matching anything.
    /// The items of lists, sets, dicts and tuples must match, since the runtime stores each item
    /// by its type and a stored item is never converted.
    #[must_use]
    pub fn matches(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Error, _) | (_, Self::Error) => true,
            (Self::Literal(own), Self::Literal(literal)) => own == literal,
            (Self::SelfType(own), _) => own.matches(other),
            (Self::Guard(own), Self::Guard(guard)) => own == guard,
            (Self::Guard(_), _) => Self::Bool.matches(other),
            (_, Self::Guard(_)) => self.matches(&Self::Bool),
            (_, Self::SelfType(own)) => self.matches(own),
            // A value of literal types is held as a value of their base types (TYP-28).
            _ if self.has_literal() || other.has_literal() => {
                self.without_literal().matches(&other.without_literal())
            }
            (Self::Abstract(own), _) => own.members.matches(other),
            (_, Self::Abstract(collection)) => self.matches(&collection.members),
            (Self::List(item), Self::List(other))
            | (Self::Iterator(item), Self::Iterator(other))
            | (Self::Iterable(item), Self::Iterable(other))
            | (Self::TupleOf(item), Self::TupleOf(other))
            | (Self::Set(item), Self::Set(other))
            | (Self::Optional(item), Self::Optional(other)) => item.matches(other),
            (Self::Dict(key, value), Self::Dict(other_key, other_value)) => {
                key.matches(other_key) && value.matches(other_value)
            }
            (
                Self::Generator {
                    yields,
                    sends,
                    returns,
                },
                Self::Generator {
                    yields: other_yields,
                    sends: other_sends,
                    returns: other_returns,
                },
            ) => {
                yields.matches(other_yields)
                    && sends.matches(other_sends)
                    && returns.matches(other_returns)
            }
            (
                Self::DictView(view, key, value),
                Self::DictView(other_view, other_key, other_value),
            ) => view == other_view && key.matches(other_key) && value.matches(other_value),
            (Self::Tuple(items), Self::Tuple(others)) => {
                items.len() == others.len()
                    && items
                        .iter()
                        .zip(others)
                        .all(|(item, other)| item.matches(other))
            }
            _ => self == other,
        }
    }

    /// Returns the class of an instance, or of an exception of a class of the program.
    #[must_use]
    pub fn class_id(&self) -> Option<crate::typed::ClassId> {
        match self {
            Self::Instance(class) => Some(class.id),
            Self::Exception(exception) => exception.class_id(),
            _ => None,
        }
    }

    /// Returns true when the type is `Any`, or a collection or a tuple that holds it, whose
    /// items the runtime compares by the kinds they are held as when the program runs, so it
    /// compares with a collection of other item types (TYP-25).
    #[must_use]
    pub fn holds_any(&self) -> bool {
        match self {
            Self::Any => true,
            Self::Tuple(items) => items.iter().any(Self::holds_any),
            Self::List(item) | Self::TupleOf(item) | Self::Set(item) => item.holds_any(),
            Self::Dict(key, value) => key.holds_any() || value.holds_any(),
            _ => false,
        }
    }

    /// Returns true when two item types differ but the runtime compares their collections item
    /// by item, as one of them holds `Any` (TYP-25).
    fn compared_when_run(left: &Self, right: &Self) -> bool {
        (left.holds_any() || right.holds_any()) && left.can_test_equality(right)
    }

    /// Returns true when the type is `Any`, or a list or a tuple that holds it, whose order
    /// the runtime decides when the program runs (TYP-25).
    #[must_use]
    pub fn orders_when_run(&self) -> bool {
        match self {
            Self::Any => true,
            Self::Tuple(items) => items.iter().any(Self::orders_when_run),
            Self::List(item) | Self::TupleOf(item) => item.orders_when_run(),
            _ => false,
        }
    }

    /// Returns true when the type is `Error`, or holds it, so a check of it would repeat an error.
    #[must_use]
    pub fn has_error(&self) -> bool {
        match self {
            Self::Error => true,
            Self::Tuple(items) => items.iter().any(Self::has_error),
            Self::List(item)
            | Self::TupleOf(item)
            | Self::Set(item)
            | Self::Iterator(item)
            | Self::Iterable(item) => item.has_error(),
            Self::Generator {
                yields,
                sends,
                returns,
            } => yields.has_error() || sends.has_error() || returns.has_error(),
            Self::Dict(key, value) | Self::DictView(_, key, value) => {
                key.has_error() || value.has_error()
            }
            Self::Optional(inner) => inner.has_error(),
            Self::Callable {
                parameters,
                returns,
            } => parameters.iter().any(Self::has_error) || returns.has_error(),
            _ => false,
        }
    }

    /// Returns the type with each `bytes` in it read as a bytearray: the result of a method of
    /// `bytes` called on a bytearray, such as `split`, which gives a list of bytearrays.
    #[must_use]
    pub fn bytes_as_bytearray(self) -> Self {
        match self {
            Self::Bytes => Self::Bytearray,
            Self::List(item) => Self::List(Box::new(item.bytes_as_bytearray())),
            Self::Tuple(items) => {
                Self::Tuple(items.into_iter().map(Self::bytes_as_bytearray).collect())
            }
            other => other,
        }
    }

    /// Returns true for `bytes` and `bytearray`, which compare and combine with each other,
    /// and which a function of `bytes` reads alike (LIB-28).
    #[must_use]
    pub const fn is_bytes_like(&self) -> bool {
        matches!(self, Self::Bytes | Self::Bytearray)
    }

    /// Returns true when `==` and `!=` accept a value of this type against one of `other`: the
    /// same type, two numbers, two bytes-like values, or tuples whose items accept each other
    /// (EXP-06).
    #[must_use]
    pub fn can_test_equality(&self, other: &Self) -> bool {
        match (self, other) {
            // An `object`, and an `Any`, compares with any value, as the value's own type
            // compares (TYP-23, TYP-25). Two type objects are equal when they are one object
            // (CLS-12), and so are two functions, so any two function values compare (FUN-05),
            // and two libraries (FFI-09).
            (Self::Object | Self::Any | Self::Error, _)
            | (_, Self::Object | Self::Any | Self::Error)
            | (Self::TypeObject(_), Self::TypeObject(_))
            | (Self::Typing(_), Self::Typing(_))
            | (Self::ForeignLibrary(_), Self::ForeignLibrary(_))
            | (Self::Callable { .. }, Self::Callable { .. }) => true,
            // The runtime compares items by the list's own item kind, so two lists compare when
            // their items have one type, or when one holds `Any`, item by item as each holds
            // its items (TYP-25).
            (Self::List(left), Self::List(right))
            | (Self::TupleOf(left), Self::TupleOf(right))
            | (Self::Set(left), Self::Set(right)) => {
                left == right || Self::compared_when_run(left, right)
            }
            (Self::Dict(left_key, left_value), Self::Dict(right_key, right_value)) => {
                self == other
                    || (self.holds_any() || other.holds_any())
                        && left_key.can_test_equality(right_key)
                        && left_value.can_test_equality(right_value)
            }
            (left, right) if left.is_bytes_like() && right.is_bytes_like() => true,
            // An instance is equal only to itself, so a class compares with its bases and its
            // subclasses, whose instances it may be (CLS-04).
            (Self::Instance(left), Self::Instance(right)) => {
                left.derives_from(right) || right.derives_from(left)
            }
            // An optional value equals `None` only when it holds none, and any other value as
            // the value it holds does (EXP-06).
            (Self::Optional(left), Self::Optional(right)) => left.can_test_equality(right),
            (Self::Optional(base), other) | (other, Self::Optional(base)) => {
                *other == Self::NoneType || base.can_test_equality(other)
            }
            // Views compare by the rules of `body/view_operator.rs` (DAT-16), and iterators by
            // `is`. A union in a variable is compared member by member, and one computed in
            // place is not compared (TYP-14).
            (
                Self::Union(_)
                | Self::DictView(..)
                | Self::Iterator(_)
                | Self::Generator { .. }
                | Self::Iterable(_)
                | Self::Module(_)
                | Self::TypeAlias(_)
                | Self::VersionInfo
                | Self::AnyModule
                | Self::Traceback,
                _,
            )
            | (
                _,
                Self::Union(_)
                | Self::DictView(..)
                | Self::Iterator(_)
                | Self::Generator { .. }
                | Self::Iterable(_)
                | Self::Module(_)
                | Self::TypeAlias(_)
                | Self::VersionInfo
                | Self::AnyModule
                | Self::Traceback,
            ) => false,
            (Self::Tuple(left), Self::Tuple(right)) => {
                left.len() == right.len()
                    && left
                        .iter()
                        .zip(right)
                        .all(|(left, right)| left.can_test_equality(right))
            }
            _ => self == other || (self.is_numeric() && other.is_numeric()),
        }
    }

    /// Returns true when `<`, `<=`, `>` and `>=` accept a value of this type against one of
    /// `other`: the same type other than `None`, two numbers, or tuples whose items order
    /// against each other (EXP-06). CPython orders tuples by the first pair of items that are
    /// not equal, so a pair of `None` items, which are always equal, is never ordered and is
    /// accepted inside a tuple. Two sets of one item type order as subsets and supersets.
    #[must_use]
    pub fn can_order(&self, other: &Self) -> bool {
        match (self, other) {
            // An `Any` value orders as the value it holds, which the runtime compares as
            // CPython does, raising `TypeError` for types that do not order (TYP-25).
            (Self::Error | Self::Any, _) | (_, Self::Error | Self::Any) => true,
            (left, right) if left.is_bytes_like() && right.is_bytes_like() => true,
            // Two lists or tuples of any length order item by item, so their items must order.
            (Self::TupleOf(left), Self::TupleOf(right)) | (Self::List(left), Self::List(right)) => {
                (left == right || left.holds_any() || right.holds_any()) && left.can_order(right)
            }
            (Self::Set(left), Self::Set(right)) => {
                left == right || Self::compared_when_run(left, right)
            }
            // Instances order through `__lt__`, or a reflected `__gt__` (CLS-07).
            (Self::Instance(left), Self::Instance(right)) => {
                (left.derives_from(right) || right.derives_from(left))
                    && (left.operators.orders() || right.operators.orders())
            }
            (Self::Tuple(left), Self::Tuple(right)) => {
                left.len() == right.len()
                    && left.iter().zip(right).all(|(left, right)| {
                        (*left == Self::NoneType && *right == Self::NoneType)
                            || left.can_order(right)
                    })
            }
            // A class orders its instances with `__lt__` and the other operator methods, which
            // are planned for 0.4 (CLS-07).
            // An `object` defines no order; a value is narrowed first (TYP-23).
            (
                Self::Parameter(_)
                | Self::Object
                | Self::Union(_)
                | Self::NoneType
                | Self::Dict(..)
                | Self::DictView(..)
                | Self::Optional(_)
                | Self::Instance(..)
                | Self::Exception(_)
                | Self::Iterator(_)
                | Self::Generator { .. }
                | Self::Iterable(_)
                | Self::Module(_)
                | Self::TypeAlias(_)
                | Self::Typing(_)
                | Self::VersionInfo
                | Self::AnyModule
                | Self::Traceback
                | Self::Range
                | Self::Slice
                | Self::CData(_)
                | Self::CDataClass(_)
                | Self::Callable { .. }
                | Self::TypeObject(_),
                _,
            )
            | (
                _,
                Self::Parameter(_)
                | Self::Object
                | Self::Union(_)
                | Self::NoneType
                | Self::Dict(..)
                | Self::DictView(..)
                | Self::Optional(_)
                | Self::Instance(..)
                | Self::Exception(_)
                | Self::Iterator(_)
                | Self::Generator { .. }
                | Self::Iterable(_)
                | Self::Module(_)
                | Self::TypeAlias(_)
                | Self::Typing(_)
                | Self::VersionInfo
                | Self::AnyModule
                | Self::Traceback
                | Self::Range
                | Self::Slice
                | Self::CData(_)
                | Self::CDataClass(_)
                | Self::Callable { .. }
                | Self::TypeObject(_),
            ) => false,
            _ => self == other || (self.is_numeric() && other.is_numeric()),
        }
    }

    /// Returns the item type of a sequence stored as a runtime list object: a `list[T]` or a
    /// `tuple[T, ...]`.
    #[must_use]
    pub fn sequence_item(&self) -> Option<&Self> {
        match self {
            Self::List(item) | Self::TupleOf(item) => Some(item),
            _ => None,
        }
    }

    /// Returns `tuple[T, ...]` for a fixed tuple whose items are all of type `item`, which it
    /// converts to where that type is expected (DAT-14).
    #[must_use]
    pub fn fits_tuple_of(&self, item: &Self) -> bool {
        // A class is held as one of its bases, as the same object (CLS-18), and so is an
        // instance of a derived class, since a tuple's items are only read.
        let fits = |each: &Self| match (each, item) {
            (Self::TypeObject(Some(own)), Self::TypeObject(Some(base))) => own.derives_from(base),
            (Self::TypeObject(_), Self::TypeObject(None)) => true,
            (Self::Instance(_), Self::Instance(_)) => each.is_upcast_to(item),
            _ => each.matches(item),
        };
        matches!(self, Self::Tuple(items) if items.iter().all(fits))
    }

    /// Returns true when a value of this type has a hash, so it may be an item of a set or a key
    /// of a dict: not a list, a set, a dict, a view or a bytearray, which change, and not a tuple
    /// that holds one (DAT-09, DAT-10, ADR-0108).
    #[must_use]
    pub fn is_hashable(&self) -> bool {
        match self {
            // An iterable may be a list, which has no hash.
            // A `ctypes` object has no hash in CPython, and a class holds no object to hash.
            Self::List(_)
            | Self::Set(_)
            | Self::Dict(..)
            | Self::DictView(..)
            | Self::Bytearray
            | Self::Iterable(_)
            | Self::CData(_)
            | Self::CDataClass(_) => false,
            Self::Tuple(items) => items.iter().all(Self::is_hashable),
            Self::TupleOf(item) | Self::Optional(item) => item.is_hashable(),
            // A class that defines `__eq__` and not `__hash__` has no hash (CLS-07).
            Self::Instance(class) => class.operators.hashable(),
            _ => true,
        }
    }

    /// Returns true for `int` and `float`.
    #[must_use]
    pub fn is_numeric(&self) -> bool {
        matches!(self, Self::Int | Self::Float)
    }

    /// Returns true when a value of this type may be used in a truth test (EXP-10).
    #[must_use]
    pub fn is_truth_testable(&self) -> bool {
        // An iterable's truth depends on which collection it is, which it does not say, and a
        // `ctypes` class holds nothing to test.
        !matches!(self, Self::Iterable(_) | Self::CDataClass(_))
    }

    /// Returns the type of the items a loop over a value of this type reads, when it is one
    /// that `Iterable[T]` takes: a built-in iterable or an iterator (TYP-15).
    ///
    /// See also `file_line`, the line a file gives.
    #[must_use]
    pub fn iterable_item(&self) -> Option<Type> {
        if let Some(line) = self.file_line() {
            return Some(line);
        }
        match self {
            Self::List(item)
            | Self::TupleOf(item)
            | Self::Set(item)
            | Self::Dict(item, _)
            | Self::Iterator(item)
            | Self::Iterable(item) => Some(item.as_ref().clone()),
            Self::Generator { yields, .. } => Some(yields.as_ref().clone()),
            // An instance of an iterator or iterable class gives its class's items (TYP-20).
            Self::Instance(class) => {
                crate::iterator_fits::iteration(class.id).map(|each| each.item().clone())
            }
            Self::DictView(view, key, value) => Some(view.item(key, value)),
            Self::Str => Some(Self::Str),
            Self::Bytes | Self::Bytearray | Self::Range => Some(Self::Int),
            // A fixed tuple whose items have one type is held as a `tuple[T, ...]` first.
            Self::Tuple(items) => {
                let (first, rest) = items.split_first()?;
                rest.iter().all(|item| item == first).then(|| first.clone())
            }
            _ => None,
        }
    }

    /// Returns the name CPython's messages give the class of a value of the type, such as
    /// `list` for `list[int]`, and `NoneType` for an optional value, which fails when it is
    /// `None`.
    #[must_use]
    pub fn class_name(&self) -> String {
        match self {
            Self::List(_) => "list".to_owned(),
            Self::Tuple(_) | Self::TupleOf(_) => "tuple".to_owned(),
            Self::Set(_) => "set".to_owned(),
            Self::Dict(..) => "dict".to_owned(),
            Self::Optional(_) | Self::NoneType => "NoneType".to_owned(),
            Self::Instance(class) => crate::check::builtin_iterators::built_in_class(&class.name)
                .unwrap_or(&class.name)
                .to_owned(),
            other => other.to_string(),
        }
    }

    /// Returns the type of a line of a file: `str` for a text file, `bytes` for a binary one,
    /// and `None` for any other type.
    #[must_use]
    pub const fn file_line(&self) -> Option<Type> {
        match self {
            Self::TextFile | Self::DescriptorFile(None) => Some(Self::Str),
            Self::BinaryFile(_) | Self::DescriptorFile(Some(_)) => Some(Self::Bytes),
            _ => None,
        }
    }

    /// Returns whether this is a file, text or binary.
    #[must_use]
    pub const fn is_file(&self) -> bool {
        matches!(
            self,
            Self::TextFile | Self::BinaryFile(_) | Self::DescriptorFile(_)
        )
    }

    /// Returns the class of a binary file, or `None` for a text file and any other type.
    #[must_use]
    pub const fn binary_kind(&self) -> Option<BinaryKind> {
        match self {
            Self::BinaryFile(kind) | Self::DescriptorFile(Some(kind)) => Some(*kind),
            _ => None,
        }
    }

    /// Returns the name of CPython's class of a file, or `None` for any other type.
    #[must_use]
    pub const fn file_class_name(&self) -> Option<&'static str> {
        match self {
            Self::TextFile | Self::DescriptorFile(None) => Some("TextIOWrapper"),
            Self::BinaryFile(kind) | Self::DescriptorFile(Some(kind)) => Some(kind.class_name()),
            _ => None,
        }
    }

    /// Returns the spelling with its article, for messages: `an int`, `a str`, `None`.
    #[must_use]
    pub fn with_article(&self) -> String {
        match self {
            Self::Int => "an int".to_owned(),
            Self::NoneType => "None".to_owned(),
            Self::Instance(class) if class.name.starts_with(['A', 'E', 'I', 'O', 'U']) => {
                format!("an {class}")
            }
            Self::Exception(class) if class.name().starts_with(['A', 'E', 'I', 'O', 'U']) => {
                format!("an {class}")
            }
            Self::Iterator(_) | Self::Iterable(_) | Self::Object => format!("an {self}"),
            Self::Any => "an `Any` value".to_owned(),
            Self::Parameter(parameter) => format!("a value of type {}", parameter.name),
            // A union of literal types is written as one `Literal[...]` (TYP-28).
            Self::Union(members) if matches!(members.first(), Some(Self::Literal(_))) => {
                format!("a {self}")
            }
            // The article reads with the first member, as in `an A | B`.
            Self::Union(members) => {
                let rest: Vec<String> = members[1..].iter().map(ToString::to_string).collect();
                format!("{} | {}", members[0].with_article(), rest.join(" | "))
            }
            // The article reads with the first member, as in `an int | None`.
            Self::Optional(inner) => {
                format!("{} | None", inner.with_article())
            }
            other => format!("a {other}"),
        }
    }

    /// Returns true when `print`, `str` and `repr` accept a value of this type.
    #[must_use]
    pub fn is_printable(&self) -> bool {
        true
    }
}

impl fmt::Display for Type {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Abstract(collection) => write!(formatter, "{collection}"),
            Self::Literal(value) => {
                crate::literal_type::write_literal(formatter, &[value.as_ref()])
            }
            Self::SelfType(_) => formatter.write_str("Self"),
            Self::Guard(guard) => write!(formatter, "{guard}"),
            Self::TypedDict(class) => formatter.write_str(&class.name),
            Self::Object => formatter.write_str("object"),
            Self::Any => formatter.write_str("Any"),
            Self::Int => formatter.write_str("int"),
            Self::Float => formatter.write_str("float"),
            Self::Bool => formatter.write_str("bool"),
            Self::Str => formatter.write_str("str"),
            Self::Bytes => formatter.write_str("bytes"),
            Self::Bytearray => formatter.write_str("bytearray"),
            Self::NoneType => formatter.write_str("None"),
            Self::Tuple(items) if items.is_empty() => formatter.write_str("tuple[()]"),
            Self::Tuple(items) => {
                formatter.write_str("tuple[")?;
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        formatter.write_str(", ")?;
                    }
                    write!(formatter, "{item}")?;
                }
                formatter.write_str("]")
            }
            Self::List(item) => write!(formatter, "list[{item}]"),
            Self::TupleOf(item) => write!(formatter, "tuple[{item}, ...]"),
            Self::Set(item) => write!(formatter, "set[{item}]"),
            Self::Dict(key, value) => write!(formatter, "dict[{key}, {value}]"),
            Self::DictView(view, key, value) => {
                write!(formatter, "{}[{key}, {value}]", view.name())
            }
            Self::Optional(inner) => write!(formatter, "{inner} | None"),
            Self::Union(members) => write_union(formatter, members),
            Self::Parameter(parameter) => formatter.write_str(&parameter.name),
            Self::Instance(class) => write!(formatter, "{class}"),
            Self::Exception(class) => write!(formatter, "{class}"),
            Self::Iterator(item) => write!(formatter, "Iterator[{item}]"),
            Self::Generator {
                yields,
                sends,
                returns,
            } => write!(formatter, "Generator[{yields}, {sends}, {returns}]"),
            Self::Iterable(item) => write!(formatter, "Iterable[{item}]"),
            Self::AnyModule => formatter.write_str("ModuleType"),
            Self::TypeAlias(Self::TYPING_ALIKE) => formatter.write_str("TypeAliasType"),
            Self::TypeAlias(floor) => write!(
                formatter,
                "TypeAliasType written alike only from Python 3.{floor}"
            ),
            Self::Typing(Self::TYPING_ALIKE) => formatter.write_str("typing value"),
            Self::Typing(floor) => write!(
                formatter,
                "typing value written alike only from Python 3.{floor}"
            ),
            Self::VersionInfo => formatter.write_str("sys.version_info"),
            Self::NotImplemented => formatter.write_str("NotImplementedType"),
            Self::TextFile => formatter.write_str("TextIOWrapper"),
            Self::BinaryFile(kind) => formatter.write_str(kind.class_name()),
            Self::DescriptorFile(kind) => write!(
                formatter,
                "{} of a file descriptor",
                kind.map_or("TextIOWrapper", BinaryKind::class_name)
            ),
            Self::Traceback => formatter.write_str("TracebackType"),
            Self::Range => formatter.write_str("range"),
            Self::Slice => formatter.write_str("slice"),
            Self::Callable {
                parameters,
                returns,
            } => {
                let parameters: Vec<String> = parameters.iter().map(ToString::to_string).collect();
                write!(
                    formatter,
                    "Callable[[{}], {returns}]",
                    parameters.join(", ")
                )
            }
            Self::SignedCallable { .. } | Self::Parameters(_) => {
                crate::callable_signature::write(self, formatter)
            }
            Self::Module(name) => write!(formatter, "module `{name}`"),
            Self::ForeignLibrary(_) => formatter.write_str("CDLL"),
            Self::CData(data) => formatter.write_str(&data.class_name()),
            Self::CDataClass(data) => write!(formatter, "type[{}]", data.class_name()),
            Self::CtypesFunction(function) => write!(formatter, "ctypes.{}", function.name()),
            Self::CtypesReference(_) => formatter.write_str("CArgObject"),
            Self::TypeObject(Some(of)) => write!(formatter, "type[{}]", of.name()),
            Self::TypeObject(None) => formatter.write_str("type"),
            Self::Error => formatter.write_str("<error>"),
        }
    }
}

/// Writes the members of a union joined by `|`, the literal members as one `Literal[...]`
/// where the first of them is (TYP-28).
fn write_union(formatter: &mut fmt::Formatter<'_>, members: &[Type]) -> fmt::Result {
    let literals: Vec<&crate::literal_type::LiteralValue> = members
        .iter()
        .filter_map(|member| match member {
            Type::Literal(value) => Some(value.as_ref()),
            _ => None,
        })
        .collect();
    let mut written_literals = false;
    for (index, member) in members.iter().enumerate() {
        if matches!(member, Type::Literal(_)) && written_literals {
            continue;
        }
        if index > 0 {
            formatter.write_str(" | ")?;
        }
        if let Type::Literal(_) = member {
            written_literals = true;
            crate::literal_type::write_literal(formatter, &literals)?;
        } else {
            write!(formatter, "{member}")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
