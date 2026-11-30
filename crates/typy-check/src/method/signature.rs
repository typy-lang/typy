//! The parameters of the methods of built-in types: their names, how a call may give them,
//! and their types (LIB-03).

use super::Method;
use crate::types::{Type, View};

/// How a call may give a parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterKind {
    /// Only by position, as most methods of built-in types take their arguments.
    Positional,
    /// By position or by its name.
    Either,
    /// Only by its name, as `reverse` of `list.sort`.
    Keyword,
    /// Every remaining positional argument, none or many, as `*others` of `set.union`.
    Rest,
}

/// What a parameter accepts.
#[derive(Clone, Debug, PartialEq)]
pub enum ParameterType {
    /// A value of this type.
    Exact(Type),
    /// A `str`, or `None` for the method's default, as `sep` of `str.split`.
    StrOrNone,
    /// An `int`, or `None` for the method's default, as `pos` of `file.truncate`.
    IntOrNone,
    /// A `str`, or a tuple of them, as `prefix` of `str.startswith`.
    Affixes,
    /// Any iterable of `str`, as the argument of `str.join`.
    Strings,
    /// A `bytes`, a bytearray, or an `int` that is one byte, as `sub` of `bytes.find`
    /// (LIB-39).
    Needle,
    /// A `bytes`, a bytearray, or a list or a `tuple[int, ...]` of `int`s, as the argument of
    /// `bytearray.extend` (LIB-28).
    ByteValues,
    /// Any iterable of this item type, as the argument of `set.update`.
    Items(Type),
    /// A dict of these key and value types, or any iterable of `(key, value)` pairs of them, as
    /// the argument of `dict.update`.
    Pairs(Type, Type),
    /// The name of a codec, a string literal the checker resolves.
    Codec,
    /// An exception, or an exception class, which is called with no arguments, as the
    /// argument of `generator.throw`.
    Exception,
    /// The name of an error handler, a string literal the checker resolves; one for decoding
    /// when `decoding` is set.
    Handler {
        /// True for `bytes.decode`.
        decoding: bool,
    },
}

/// One parameter of a method.
#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    /// The name CPython gives it.
    pub name: &'static str,
    /// What it accepts.
    pub ty: ParameterType,
    /// How a call may give it.
    pub kind: ParameterKind,
    /// True when a call must give it; otherwise it has Python's default.
    pub required: bool,
}

/// The parameters of a method, in order, and its result.
#[derive(Clone, Debug, PartialEq)]
pub struct MethodSignature {
    /// The parameters.
    pub parameters: Vec<Parameter>,
    /// The result type.
    pub result: Type,
}

fn parameter(
    name: &'static str,
    ty: ParameterType,
    kind: ParameterKind,
    required: bool,
) -> Parameter {
    Parameter {
        name,
        ty,
        kind,
        required,
    }
}

/// A parameter given only by position.
fn positional(name: &'static str, ty: Type, required: bool) -> Parameter {
    parameter(
        name,
        ParameterType::Exact(ty),
        ParameterKind::Positional,
        required,
    )
}

/// `start` and `end`, which a search or a match may give after its first argument.
fn bounds() -> [Parameter; 2] {
    [
        positional("start", Type::Int, false),
        positional("end", Type::Int, false),
    ]
}

impl Method {
    /// Returns the signature of a method of a generator that yields `yields` and is sent
    /// `sends`: `send` takes an `S` and `throw` an exception, and both give the next item.
    fn generator_signature(self, yields: &Type, sends: &Type) -> MethodSignature {
        let (parameters, result) = match self {
            Self::GeneratorSend => (
                vec![positional("value", sends.clone(), true)],
                yields.clone(),
            ),
            Self::GeneratorThrow => (
                vec![positional_as("value", ParameterType::Exception, true)],
                yields.clone(),
            ),
            _ => (Vec::new(), Type::NoneType),
        };
        MethodSignature { parameters, result }
    }

    /// Returns the signature of a method of `bytes` called on a bytearray: it takes what the
    /// method of `bytes` takes and gives a bytearray where that gives `bytes` (ADR-0108); `None`
    /// for any other receiver or method.
    fn bytearray_signature(self, receiver: &Type) -> Option<MethodSignature> {
        if *receiver != Type::Bytearray || Self::of(&Type::Bytes, self.name()) != Some(self) {
            return None;
        }
        let MethodSignature { parameters, result } = self.signature(&Type::Bytes);
        Some(MethodSignature {
            parameters,
            result: result.bytes_as_bytearray(),
        })
    }

    /// Returns the signature of the method on a receiver of type `receiver`, which is the type
    /// `of` found the method on.
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "one arm per method, a table")]
    pub fn signature(self, receiver: &Type) -> MethodSignature {
        if let Some(signature) = self.bytearray_signature(receiver) {
            return signature;
        }
        if let Type::Dict(key, value) = receiver {
            return self.dict_signature(receiver, key, value);
        }
        if let Type::Generator { yields, sends, .. } = receiver {
            return self.generator_signature(yields, sends);
        }
        let item = match receiver {
            Type::Set(item) => item.as_ref().clone(),
            Type::Bytearray => Type::Int,
            _ => receiver.sequence_item().cloned().unwrap_or(Type::Error),
        };
        let line = || receiver.file_line().unwrap_or(Type::Str);
        let other = || {
            vec![positional_as(
                "other",
                ParameterType::Items(item.clone()),
                true,
            )]
        };
        let others = || {
            vec![parameter(
                "others",
                ParameterType::Items(item.clone()),
                ParameterKind::Rest,
                false,
            )]
        };
        let (parameters, result) = match self {
            Self::SetAdd | Self::SetRemove | Self::SetDiscard => {
                (vec![positional("object", item, true)], Type::NoneType)
            }
            Self::SetPop => (Vec::new(), item),
            Self::SetUnion | Self::SetIntersection | Self::SetDifference => {
                (others(), receiver.clone())
            }
            Self::SetSymmetricDifference => (other(), receiver.clone()),
            Self::SetUpdate | Self::SetIntersectionUpdate | Self::SetDifferenceUpdate => {
                (others(), Type::NoneType)
            }
            Self::SetSymmetricDifferenceUpdate => (other(), Type::NoneType),
            Self::SetIssubset | Self::SetIssuperset | Self::SetIsdisjoint => (other(), Type::Bool),
            Self::ListAppend => (vec![positional("object", item, true)], Type::NoneType),
            Self::ListRemove => (vec![positional("value", item, true)], Type::NoneType),
            Self::ListPop => (vec![positional("index", Type::Int, false)], item),
            Self::ListInsert => (
                vec![
                    positional("index", Type::Int, true),
                    positional("object", item, true),
                ],
                Type::NoneType,
            ),
            Self::ListExtend if *receiver == Type::Bytearray => (
                vec![positional_as(
                    "iterable_of_ints",
                    ParameterType::ByteValues,
                    true,
                )],
                Type::NoneType,
            ),
            Self::ListExtend => (
                vec![positional("iterable", receiver.clone(), true)],
                Type::NoneType,
            ),
            Self::ListIndex | Self::ListCount | Self::TupleIndex | Self::TupleCount => {
                (vec![positional("value", item, true)], Type::Int)
            }
            Self::ListClear
            | Self::ListReverse
            | Self::SetClear
            | Self::TextFlush
            | Self::TextClose => (Vec::new(), Type::NoneType),
            // A text file reads and writes `str`, a binary file `bytes` (LIB-14).
            Self::TextRead | Self::TextReadline => (
                vec![positional_as("size", ParameterType::IntOrNone, false)],
                line(),
            ),
            Self::TextReadlines => (Vec::new(), Type::List(Box::new(line()))),
            Self::TextFileno | Self::TextTell => (Vec::new(), Type::Int),
            Self::TextIsatty | Self::TextReadable | Self::TextWritable | Self::TextSeekable => {
                (Vec::new(), Type::Bool)
            }
            Self::TextSeek => (
                vec![
                    positional("cookie", Type::Int, true),
                    positional("whence", Type::Int, false),
                ],
                Type::Int,
            ),
            Self::TextTruncate => (
                vec![positional_as("pos", ParameterType::IntOrNone, false)],
                Type::Int,
            ),
            Self::TextWritelines => (
                vec![positional_as("lines", ParameterType::Strings, true)],
                Type::NoneType,
            ),
            Self::ListCopy | Self::SetCopy => (Vec::new(), receiver.clone()),
            Self::TextWrite => (vec![positional("text", line(), true)], Type::Int),
            Self::ListSort => (
                vec![parameter(
                    "reverse",
                    ParameterType::Exact(Type::Bool),
                    ParameterKind::Keyword,
                    false,
                )],
                Type::NoneType,
            ),
            _ => return self.str_signature(receiver),
        };
        MethodSignature { parameters, result }
    }

    /// Returns the signature of a method of a dict of `key` and `value`.
    fn dict_signature(self, receiver: &Type, key: &Type, value: &Type) -> MethodSignature {
        let view = |view| Type::DictView(view, Box::new(key.clone()), Box::new(value.clone()));
        let (parameters, result) = match self {
            Self::DictGet | Self::DictSetdefault | Self::DictPop => (
                vec![
                    positional("key", key.clone(), true),
                    positional("default", value.clone(), false),
                ],
                value.clone(),
            ),
            Self::DictPopitem => (Vec::new(), Type::Tuple(vec![key.clone(), value.clone()])),
            Self::DictKeys => (Vec::new(), view(View::Keys)),
            Self::DictValues => (Vec::new(), view(View::Values)),
            Self::DictItems => (Vec::new(), view(View::Items)),
            Self::DictUpdate => (
                vec![positional_as(
                    "other",
                    ParameterType::Pairs(key.clone(), value.clone()),
                    false,
                )],
                Type::NoneType,
            ),
            Self::DictCopy => (Vec::new(), receiver.clone()),
            _ => (Vec::new(), Type::NoneType),
        };
        MethodSignature { parameters, result }
    }

    /// Returns the signature of a method of `int` or `float`, and of `int.from_bytes` on its
    /// bytes (LIB-37); `None` for any other method.
    fn number_signature(self) -> Option<MethodSignature> {
        let (parameters, result) = match self {
            Self::IntBitLength | Self::IntBitCount => (Vec::new(), Type::Int),
            Self::IntToBytes => (
                vec![
                    either("length", ParameterType::Exact(Type::Int)),
                    either("byteorder", ParameterType::Exact(Type::Str)),
                    signed(),
                ],
                Type::Bytes,
            ),
            Self::IntFromBytes => (
                vec![
                    either("byteorder", ParameterType::Exact(Type::Str)),
                    signed(),
                ],
                Type::Int,
            ),
            Self::IntAsIntegerRatio | Self::FloatAsIntegerRatio => {
                (Vec::new(), Type::Tuple(vec![Type::Int, Type::Int]))
            }
            _ => return None,
        };
        Some(MethodSignature { parameters, result })
    }

    /// Returns the signature of a method of `str`, or of `bytes` when `text` is `bytes`.
    fn str_signature(self, text: &Type) -> MethodSignature {
        if let Some(signature) = self.number_signature() {
            return signature;
        }
        let strings = Type::List(Box::new(text.clone()));
        let (parameters, result) = match self {
            // A search of `bytes` takes an `int` as the one byte it is (LIB-39).
            Self::StrFind | Self::StrRfind | Self::StrIndex | Self::StrRindex | Self::StrCount
                if *text == Type::Bytes =>
            {
                (
                    searched(positional_as("sub", ParameterType::Needle, true)),
                    Type::Int,
                )
            }
            Self::StrFind | Self::StrRfind | Self::StrIndex | Self::StrRindex | Self::StrCount => {
                (searched(positional("sub", text.clone(), true)), Type::Int)
            }
            Self::StrStartswith | Self::StrEndswith => (
                searched(positional_as("prefix", ParameterType::Affixes, true)),
                Type::Bool,
            ),
            Self::StrSplit | Self::StrRsplit => (
                vec![
                    either("sep", ParameterType::StrOrNone),
                    either("maxsplit", ParameterType::Exact(Type::Int)),
                ],
                strings,
            ),
            Self::StrSplitlines => (
                vec![either("keepends", ParameterType::Exact(Type::Bool))],
                strings,
            ),
            Self::StrPartition | Self::StrRpartition => (
                vec![positional("sep", text.clone(), true)],
                Type::Tuple(vec![text.clone(), text.clone(), text.clone()]),
            ),
            Self::StrJoin => (
                vec![positional_as("iterable", ParameterType::Strings, true)],
                text.clone(),
            ),
            Self::StrStrip | Self::StrLstrip | Self::StrRstrip => (
                vec![positional_as("chars", ParameterType::StrOrNone, false)],
                text.clone(),
            ),
            Self::StrRemoveprefix => (vec![positional("prefix", text.clone(), true)], text.clone()),
            Self::StrRemovesuffix => (vec![positional("suffix", text.clone(), true)], text.clone()),
            Self::StrReplace => (
                vec![
                    positional("old", text.clone(), true),
                    positional("new", text.clone(), true),
                    positional("count", Type::Int, false),
                ],
                text.clone(),
            ),
            Self::StrCenter | Self::StrLjust | Self::StrRjust => (
                vec![
                    positional("width", Type::Int, true),
                    positional("fillchar", text.clone(), false),
                ],
                text.clone(),
            ),
            Self::StrZfill => (vec![positional("width", Type::Int, true)], text.clone()),
            Self::StrExpandtabs => (
                vec![either("tabsize", ParameterType::Exact(Type::Int))],
                text.clone(),
            ),
            Self::StrEncode | Self::BytesDecode => (
                vec![
                    either("encoding", ParameterType::Codec),
                    either(
                        "errors",
                        ParameterType::Handler {
                            decoding: self == Self::BytesDecode,
                        },
                    ),
                ],
                if self == Self::StrEncode {
                    Type::Bytes
                } else {
                    Type::Str
                },
            ),
            Self::StrUpper
            | Self::StrLower
            | Self::StrCasefold
            | Self::StrSwapcase
            | Self::StrCapitalize
            | Self::StrTitle => (Vec::new(), text.clone()),
            Self::BytesHex => (Vec::new(), Type::Str),
            Self::SliceIndices => (
                vec![positional("len", Type::Int, true)],
                Type::Tuple(vec![Type::Int, Type::Int, Type::Int]),
            ),
            Self::RangeIndex | Self::RangeCount => {
                (vec![positional("value", Type::Int, true)], Type::Int)
            }
            _ => (Vec::new(), Type::Bool),
        };
        MethodSignature { parameters, result }
    }
}

/// A parameter given only by position, of any parameter type.
fn positional_as(name: &'static str, ty: ParameterType, required: bool) -> Parameter {
    parameter(name, ty, ParameterKind::Positional, required)
}

/// An optional parameter given by position or by name.
fn either(name: &'static str, ty: ParameterType) -> Parameter {
    parameter(name, ty, ParameterKind::Either, false)
}

/// `signed` of `int.to_bytes` and `int.from_bytes`, given only by its name.
fn signed() -> Parameter {
    parameter(
        "signed",
        ParameterType::Exact(Type::Bool),
        ParameterKind::Keyword,
        false,
    )
}

/// What a search looks for, then `start` and `end`.
fn searched(first: Parameter) -> Vec<Parameter> {
    std::iter::once(first).chain(bounds()).collect()
}
