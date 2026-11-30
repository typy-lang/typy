//! The runtime functions TyIR calls, with their signatures (detailed design section 14).

use crate::types::TyirType;

/// A function of the runtime library. The runtime's symbol is `typy_rt_` followed by `name()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[allow(
    missing_docs,
    reason = "each variant is described by its row in `signature`"
)]
pub enum RuntimeFunction {
    IntFloorDivide,
    IntModulo,
    IntPower,
    IntPowerModulo,
    IntLeftShift,
    IntRightShift,
    IntTrueDivide,
    IntToFloat,
    IntAbsolute,
    IntToStr,
    IntFromStr,
    CompareIntFloat,
    FloatDivide,
    FloatFloorDivide,
    FloatModulo,
    FloatPower,
    FloatAbsolute,
    FloatToInt,
    /// Part 0 or 1 of `float.as_integer_ratio()` (LIB-37).
    FloatRatio,
    /// `float.is_integer()` (LIB-37).
    FloatIsInteger,
    /// Whether two float items of a tuple are the same: equal, or of the same bits (ADR-0171).
    FloatSame,
    /// `int.bit_length()` (LIB-37).
    IntBitLength,
    /// `int.bit_count()` (LIB-37).
    IntBitCount,
    /// `int.to_bytes(length, byteorder, signed=...)` (LIB-37).
    IntToBytes,
    /// `int.from_bytes(data, byteorder, signed=...)` (LIB-37).
    IntFromBytes,
    FloatToStr,
    FloatFromStr,
    StrConcat,
    StrRepeat,
    StrIndex,
    StrLength,
    StrCompare,
    StrRepr,
    Chr,
    Ord,
    WriteStdout,
    WriteStdoutChecked,
    CheckStack,
    RangeCheckStep,
    NameError,
    /// Raises `AttributeError: type object 'C' has no attribute 'x'` for a class variable
    /// read before the module assigns it, the class's name and the variable's (CLS-51).
    ClassAttributeError,
    ModuleAttributeError,
    ModuleImportError,
    ListNew,
    ListDerive,
    ListAppend,
    ListLength,
    ListGet,
    ListSet,
    ListEqual,
    ListContains,
    ListRepr,
    ListSlice,
    StrSlice,
    ListPop,
    ListInsert,
    ListExtend,
    ListRemove,
    ListIndex,
    ListCount,
    ListClear,
    ListCopy,
    ListReverse,
    ListConcat,
    ListRepeat,
    ListCompare,
    ListSort,
    /// Sorts a list in place by a list of their keys (FUN-05).
    ListSortKeyed,
    /// Keeps the best key so far and its item for `min` or `max` with a key (FUN-05).
    ListKeepExtreme,
    ListExtreme,
    ListSumInt,
    /// Adds a start and the number of true items of a list of bools (DAT-19).
    ListSumBool,
    ListSumFloat,
    ListAny,
    ListAll,
    ZipUnequal,
    FloatRound,
    FloatRoundDigits,
    IntRoundDigits,
    StrContains,
    TupleSeal,
    StrSearch,
    StrMatch,
    StrMatchAny,
    StrStrip,
    StrRemoveAffix,
    StrReplace,
    StrPad,
    StrZfill,
    StrExpandtabs,
    StrIsascii,
    StrSplit,
    StrSplitlines,
    StrPartition,
    StrJoin,
    StrCase,
    StrTest,
    BytesConcat,
    BytesRepeat,
    BytesSlice,
    BytesGet,
    BytesLength,
    BytesCompare,
    BytesContains,
    BytesContainsByte,
    BytesZeros,
    /// A `bytes` of one byte, which a search of `bytes` takes for an `int` (LIB-39).
    BytesOfByte,
    /// The seconds of a clock of the system (LIB-30).
    SystemClock,
    /// The nanoseconds of a clock of the system (LIB-30).
    SystemClockNs,
    /// `time.sleep` (LIB-30).
    SystemSleep,
    /// The ten fields of a time, local or in UTC (LIB-30).
    SystemBrokenDown,
    /// The name of the local time zone at a time (LIB-30).
    SystemZoneOf,
    /// `time.mktime` of the nine fields of a time (LIB-30).
    SystemMktime,
    /// `time.strftime` of the fields, the zone and its offset of a time (LIB-30).
    SystemStrftime,
    /// `time.timezone`, `time.altzone` and `time.daylight` (LIB-30).
    SystemZoneInfo,
    /// `time.tzname` (LIB-30).
    SystemZoneNames,
    /// Random bytes of the system (LIB-30).
    SystemUrandom,
    /// The SHA-512 digest of bytes (LIB-30).
    SystemSha512,
    /// The status of a path, or its error number (LIB-35).
    SystemStat,
    /// The status of an open descriptor, or its error number (LIB-35).
    SystemFstat,
    /// The working directory (LIB-35).
    SystemGetcwd,
    /// The target of a symbolic link (LIB-35).
    SystemReadlink,
    /// The text of an error number (LIB-35).
    SystemStrerror,
    /// The value of an environment variable, if it is set (LIB-35).
    SystemGetenv,
    /// The home directory of a user, if there is one (LIB-35).
    SystemHome,
    /// The names of the entries of a directory (LIB-35).
    SystemListdir,
    /// Makes a directory, giving its error number (LIB-35).
    SystemMkdir,
    /// Removes an empty directory, giving its error number (LIB-35).
    SystemRmdir,
    /// Removes a file, giving its error number (LIB-35).
    SystemUnlink,
    /// Renames an entry, giving its error number (LIB-35).
    SystemRename,
    /// Sets a file's times or creates it, giving its error number (LIB-35).
    SystemTouch,
    /// A shallow copy of an object, `copy.copy` (LIB-33).
    SystemCopy,
    /// A deep copy of an object through a memo, `copy.deepcopy` (LIB-33).
    SystemDeepcopy,
    BytesFromList,
    BytesRepr,
    BytearrayNew,
    BytearrayFromBytes,
    BytearrayFromList,
    BytearrayAdopt,
    BytearrayBuffer,
    BytearrayToBytes,
    BytearrayLength,
    BytearrayGet,
    BytearraySet,
    BytearrayDelete,
    BytearraySlice,
    BytearraySetSlice,
    BytearrayDeleteSlice,
    BytearrayAppend,
    BytearrayExtend,
    BytearrayExtendList,
    BytearrayInsert,
    BytearrayPop,
    BytearrayRemove,
    BytearrayReverse,
    BytearrayClear,
    BytearrayCopy,
    BytearrayConcat,
    BytearrayRepeat,
    BytearrayRepeatInPlace,
    BytearrayContainsByte,
    BytearrayRepr,
    BytearrayConvertList,
    StrEncode,
    BytesDecode,
    BytesSearch,
    BytesMatch,
    BytesMatchAny,
    BytesSplit,
    BytesSplitlines,
    BytesPartition,
    BytesJoin,
    BytesStrip,
    BytesRemoveAffix,
    BytesReplace,
    BytesPad,
    BytesZfill,
    BytesExpandtabs,
    BytesIsascii,
    BytesCase,
    BytesTest,
    BytesHex,
    SetNew,
    SetAdd,
    SetContains,
    SetDiscard,
    SetRemove,
    SetPop,
    SetClear,
    SetLength,
    SetNext,
    SetItem,
    SetRepr,
    SetCopy,
    SetCompare,
    SetExtend,
    SetIntersect,
    SetSubtract,
    SetRemoveAll,
    SetSymmetric,
    SetToggle,
    SetReplace,
    SetRelation,
    DictNew,
    DictDerive,
    DictSet,
    DictFind,
    DictContains,
    DictGet,
    DictGetOr,
    DictKey,
    DictValue,
    DictPop,
    DictPopOr,
    DictPopitem,
    DictSetdefault,
    DictLength,
    DictClear,
    DictNext,
    DictLastEntry,
    DictPrevious,
    DictCopy,
    DictUpdate,
    DictEqual,
    DictRepr,
    DictView,
    DictViewDict,
    DictViewContains,
    DictViewLength,
    DictViewText,
    DictViewCombine,
    DictViewCompare,
    RangeLast,
    InstanceText,
    TypeText,
    TypeName,
    TypeAliasName,
    TypeAliasModule,
    /// A new copy of the static description of an alias a function defines, which each run of
    /// its `type` statement makes (TYP-18).
    TypeAliasNew,
    /// Checks that a call through a function value with `*` gives as many values as its
    /// `Callable` takes, raising CPython's `TypeError` naming the function (EXP-22).
    ValueArity,
    /// Checks the keywords `print` took from `**` dicts, raising CPython's error for one whose
    /// value it cannot take (EXP-22).
    PrintCheck,
    /// The `sep` or `end` `print` takes from its `**` dicts, or the default given.
    PrintText,
    /// The file `print` takes from its `**` dicts, or standard output.
    PrintFile,
    /// Whether `print` flushes, from its `**` dicts.
    PrintFlush,
    /// A new bound method of the descriptor and the instance, which it holds a reference to
    /// (FUN-05).
    MethodNew,
    /// A new method of a built-in type read through a value, such as `words.append`, of a
    /// hidden function's descriptor and the value (FUN-08, ADR-0077).
    BuiltinMethodNew,
    /// A bound method of a descriptor and an instance, or a static method's function object,
    /// as the `bool` says (FUN-09).
    MethodOrFunction,
    /// Boxes an `int` word as an object, for a value of type `object` (TYP-23, ADR-0090).
    BoxInt,
    /// Boxes a `float` as an object (TYP-23).
    BoxFloat,
    /// Gives the immortal `True` or `False` object (TYP-23).
    BoxBool,
    /// Gives the immortal `None` object (TYP-23).
    BoxNone,
    /// Reads the `int` word of a boxed `int`, a large integer or a `bool` (TYP-23).
    UnboxInt,
    /// Reads the value of a boxed `float` (TYP-23).
    UnboxFloat,
    /// Reads the value of `True` or `False` (TYP-23).
    UnboxBool,
    /// Raises `NameError` for a captured variable, named by the `str`, that has no value yet
    /// (FUN-04).
    FreeVariableUnbound,
    ExceptionNew,
    ExceptionPartText,
    ExceptionArgsLength,
    ExceptionPartTruth,
    ExceptionPartEqual,
    ExceptionArgumentsMatch,
    ExceptionArgumentsAddress,
    /// Makes an exception of a class from a list of the values `*` gave (EXP-22).
    ExceptionFromList,
    /// Raises `TypeError` for keywords `**` gave a call of an exception class (EXP-22).
    ExceptionKeywords,
    /// Tests that every item of `args` is held as a list of one item type holds it (EXP-22).
    ExceptionArgumentsAll,
    /// Reads `args` as a `tuple[T, ...]` (EXP-22).
    ExceptionArgumentsTuple,
    OsErrorNew,
    PercentDynamic,
    ExceptionSetCause,
    ExceptionThrow,
    ExceptionHandled,
    ExceptionClass,
    ExceptionText,
    ExceptionMatches,
    ExceptionEnter,
    ExceptionLeave,
    /// Keeps an object with an exception's traceback, which takes over the reference: a
    /// variable of a function the exception leaves (FUN-11, ADR-0070).
    ExceptionKeep,
    ExceptionSetArguments,
    IteratorNew,
    /// A new iterator that reads a list, a `tuple[T, ...]`, a `str`, a `bytes`, a range, a
    /// dict or a view of one from its last item, held as an `Iterable[T]`, with the layout of
    /// the pair of a view of items (LIB-20).
    IteratorReversed,
    IterableIterator,
    /// Makes `zip(*iterables)` of a list of iterables (EXP-22).
    ZipMany,
    /// What `next()` steps for a value held as an `Iterator[T]`: the iterator itself, or a
    /// wrapper of an instance of a class with `__next__` (TYP-20).
    IteratorStepper,
    /// `iter()` of a value held as an `Iterable[T]`: what an instance's `__iter__` returns, as
    /// it is, or a new iterator (TYP-20).
    Iter,
    IteratorAdvance,
    IteratorItem,
    /// `generator.send(value)`: steps the generator with the value's bits and whether it is
    /// `None`, then gives whether it yielded (SMT-11, ADR-0063).
    GeneratorSend,
    /// `generator.throw(exception)`: raises the exception at the generator's `yield`.
    GeneratorThrow,
    /// `generator.close()`: raises `GeneratorExit` at the generator's `yield` (FUN-11).
    GeneratorClose,
    /// `return value` of a generator's body: keeps the value's bits, owned, as its result.
    GeneratorSetResult,
    /// Whether an iterator is a generator that holds its body's return value.
    GeneratorHasResult,
    /// The bits of the return value an iterator's generator holds, borrowed; `TypeError`
    /// when it holds none.
    GeneratorResult,
    /// One step of `yield from`: resumes the iterator as the generator was resumed, and
    /// gives whether it yielded (SMT-11).
    GeneratorDelegate,
    /// The values of an iterable for unpacking targets, in a new list, with CPython's
    /// `ValueError` when there are too few or too many (SMT-02, EXP-17).
    Unpack,
    /// Records a keyword name of a call that unpacks, with CPython's `TypeError` for one given
    /// twice (EXP-17, ADR-0073).
    CallName,
    /// Merges the dict of a `**` argument into a call's keywords (EXP-17, ADR-0073).
    CallMerge,
    /// Checks a call that unpacks against its callee's parameters, with CPython's `TypeError`
    /// (EXP-17, ADR-0073).
    CallCheck,
    ObjectType,
    ObjectRepr,
    ObjectStr,
    ObjectIsTrue,
    IsInstance,
    IntLength,
    Traceback,
    ListDelete,
    ListDeleteSlice,
    ListAssignSlice,
    RangeNew,
    RangeLength,
    RangeBound,
    /// `range.index(value)`, or `ValueError` (LIB-40).
    RangeIndex,
    /// `range.count(value)`, 1 or 0 (LIB-40).
    RangeCount,
    RangeGet,
    RangeSlice,
    RangeContains,
    /// Whether a `float` is a value of a range, as a whole number it holds (DAT-17).
    RangeContainsFloat,
    RangeEqual,
    FormatInt,
    FormatBool,
    FormatFloat,
    FormatStr,
    FormatOther,
    /// `format(object, spec)` of an object held as `object` or `Any`, by its own type's
    /// rules (TYP-23, TYP-25).
    FormatObject,
    PercentInt,
    PercentFloat,
    PercentStr,
    PercentChar,
    PercentCharStr,
    SysArgv,
    SysStdout,
    SysStdin,
    SysVersionInfo,
    NotImplemented,
    /// Raises the `TypeError` of an arithmetic operator whose methods all gave way (CLS-21).
    OperandsUnsupported,
    /// Raises the `TypeError` of a checked `cast`, named by the cast's type and the value's
    /// class (TYP-24).
    CastFailed,
    /// Raises the `TypeError` of an `Any` value of another type than the one declared where
    /// it is converted (TYP-25).
    AnyFailed,
    /// Raises the `AttributeError` of an attribute no type of an `Any` value has (TYP-25).
    AnyAttributeError,
    /// Raises the `AttributeError` of assigning an attribute no type of an `Any` value has
    /// (TYP-25).
    AnyStoreError,
    /// Raises the `TypeError` of a unary operator the type of its `Any` operand does not
    /// define (TYP-25).
    AnyUnaryError,
    /// `container[key]` of a built-in collection an `Any` value holds (TYP-25).
    AnyGetItem,
    /// `container[key] = value` of a built-in collection an `Any` value holds (TYP-25).
    AnySetItem,
    /// `len(object)` of a built-in collection an `Any` value holds (TYP-25).
    AnyLength,
    /// `value in container` of a built-in collection an `Any` value holds (TYP-25).
    AnyContains,
    /// An iterator over an `Any` value that gives each item as an object (TYP-25).
    AnyIterator,
    /// Raises the `AttributeError` of a method no built-in collection an `Any` value holds
    /// has, before the call's arguments are evaluated (TYP-25).
    AnyMethodFound,
    /// A method of a built-in collection an `Any` value holds, given a list of objects and a
    /// dict of keywords (TYP-25).
    AnyMethod,
    /// An ordering of two objects `Any` values hold, as CPython orders them (TYP-25).
    AnyOrder,
    /// Raises the `TypeError` of a builtin given an `Any` value of a type it does not take
    /// (TYP-25).
    AnyBuiltinError,
    /// A bound of a slice an `Any` value gives, an `int | None` (TYP-25).
    AnySliceBound,
    /// A binary operator of two objects `Any` values hold, by its symbol, which performs it on
    /// the built-in containers and raises CPython's `TypeError` for other operands (TYP-25).
    AnyBinary,
    /// A slice of a built-in sequence an `Any` value holds, its bounds objects (TYP-25).
    AnySlice,
    /// `sum(iterable, start)` of an `Any` iterable or start, which adds the items as objects
    /// as CPython 3.14 adds them (TYP-25).
    AnySum,
    /// `dict(iterable)` of an `Any` iterable, a dict of open keys and values (TYP-25).
    AnyDict,
    /// `reversed(object)` of an `Any` value, an iterator as an object (TYP-25).
    AnyReversed,
    /// `list.sort(key=..., reverse=...)` of a list an `Any` value holds, given the keys the
    /// program computed (TYP-25).
    AnySortKeyed,
    /// An `Any` value converted to a container of declared item types, which its shape text
    /// describes, with the classes it names (TYP-25, ADR-0127).
    AnyToContainer,
    /// Whether an object is the container a shape text describes, holding its items as
    /// declared, with the classes it names, as a guard narrows it (TYP-37, ADR-0159).
    ContainerIs,
    /// The iterator `next` steps for an `Any` value, which gives each item as an object
    /// (TYP-25).
    AnyAsIterator,
    /// A call of an `Any` value with a list of positional arguments and a dict of keyword
    /// arguments, through the boxed entry of the function it holds (TYP-25, ADR-0128).
    AnyCall,
    /// Binds a call's arguments to the parameters of the function a description names, as
    /// CPython binds them, for its boxed entry (TYP-25, ADR-0128).
    AnyBind,
    /// `del container[key]` of an `Any` value (TYP-25).
    AnyDeleteItem,
    /// Adds the entries of an `Any` value to the dict a display makes, as `{**mapping}` does
    /// (TYP-25).
    AnyMerge,
    /// `isinstance(value, classes)` of classes held as `Any`, an object (TYP-25).
    AnyIsInstance,
    /// `issubclass(class, classes)` of a class or classes held as `Any`, an object (TYP-25).
    AnyIsSubclass,
    /// Raises the `TypeError` of a `TypeGuard` or `TypeIs` function whose result the value
    /// it tests does not bear out (TYP-31).
    GuardFailed,
    /// Raises the `TypeError` of an ordering whose methods all gave way (CLS-21).
    OrderingUnsupported,
    /// Raises the exception a method a type object's slot called raised (CLS-22).
    SlotRaised,
    /// `slice(start, stop, step)`, each an `int` word or 0 for `None` (CLS-23).
    SliceNew,
    /// `start`, `stop` or `step` of a slice, by its position (CLS-23).
    SliceBound,
    /// One value of `slice.indices(length)`, by its position (CLS-23).
    SliceIndex,
    /// Whether two slices are equal (CLS-23).
    SliceEqual,
    /// Whether an object's header holds a type ID (TYP-14).
    ObjectHasTypeId,
    /// Whether two objects of any types are equal, through the `equal` slot of the class
    /// that decides, as a union of objects compares them (GEN-10).
    ObjectsEqual,
    /// Whether a type object is a class or derives from another, both as words (CLS-18).
    TypeDerivesFrom,
    /// Whether a type object is or derives from one of the classes a `tuple[type, ...]`
    /// holds, both as words (CLS-18, CLS-19).
    TypeDerivesFromAny,
    /// Whether two function values stand for one function: the same object, or two objects
    /// of functions that capture nothing whose descriptors name one identity (ADR-0076).
    SameFunction,
    /// An `int` as a `double` for a `c_float` or `c_double` argument at the position the
    /// second argument gives, or `ctypes.ArgumentError` for one too large (FFI-03).
    CtypesFloatArgument,
    SysGetRecursionLimit,
    SysSetRecursionLimit,
    SysStderr,
    TextWrite,
    TextFlush,
    Open,
    TextClose,
    TextEnter,
    TextRead,
    TextReadline,
    TextReadlines,
    TextWritelines,
    TextName,
    TextMode,
    TextFileno,
    TextState,
    TextSeek,
    TextTell,
    TextTruncate,
    BinaryRead,
    BinaryReadline,
    BinaryReadlines,
    BinaryWrite,
    OpenDescriptor,
    TextDescriptorName,
    ListAppendMoved,
    ListSetMoved,
    ListInsertMoved,
    SetAddMoved,
    DictSetMoved,
    Input,
    MathAcos,
    MathAcosh,
    MathAsin,
    MathAsinh,
    MathAtan,
    MathAtanh,
    MathCbrt,
    MathCos,
    MathCosh,
    MathErf,
    MathErfc,
    MathExp,
    MathExp2,
    MathExpm1,
    MathLog1p,
    MathSin,
    MathSinh,
    MathSqrt,
    MathTan,
    MathTanh,
    MathLogFloat,
    MathLog2Float,
    MathLog10Float,
    MathFabs,
    MathDegrees,
    MathRadians,
    MathFloor,
    MathCeil,
    MathFrexpMantissa,
    MathModfFraction,
    MathModfIntegral,
    MathUlp,
    MathFrexpExponent,
    MathIsfinite,
    MathIsinf,
    MathIsnan,
    MathIsnormal,
    MathIssubnormal,
    MathSignbit,
    MathAtan2,
    MathCopysign,
    MathFmod,
    MathRemainder,
    MathPow,
    MathLogDivide,
    MathFmax,
    MathFmin,
    MathFma,
    MathLdexp,
    MathNextafter,
    MathIsclose,
    MathHypot,
    MathLogInt,
    MathLog2Int,
    MathLog10Int,
    MathFactorial,
    MathIsqrt,
    MathPermAll,
    MathComb,
    MathPerm,
    MathGcd,
    MathLcm,
    /// `math.gcd(*values)` of a list of `int`s (EXP-22).
    MathGcdList,
    /// `math.lcm(*values)` of a list of `int`s (EXP-22).
    MathLcmList,
    MathGamma,
    MathLgamma,
    MathFsum,
    MathDist,
    MathProdInt,
    MathProdFloat,
    MathProdMixed,
    MathHasFloat,
    HashValue,
    MathSumprodInt,
    MathSumprodFloat,
    Ascii,
    /// `T()`: a new `ctypes` object of a class, every byte zero (FFI-03).
    CdataNew,
    /// The `value` of an integer scalar.
    CdataGetInt,
    /// Sets an integer scalar, wrapped to its width.
    CdataSetInt,
    /// The `value` of a `c_float` or `c_double`.
    CdataGetFloat,
    /// Sets a `c_float` or `c_double`.
    CdataSetFloat,
    /// The `value` of a `c_bool`.
    CdataGetBool,
    /// Sets a `c_bool`.
    CdataSetBool,
    /// The `value` of a `c_char_p`: `bytes`, or `None` for null.
    CdataGetBytes,
    /// Sets a `c_char_p`, which keeps the `bytes` alive.
    CdataSetBytes,
    /// The `value` of a `c_void_p`: an `int`, or `None` for null.
    CdataGetAddress,
    /// Sets a `c_void_p`.
    CdataSetAddress,
    /// `pointer(x)`: a new pointer of a class that keeps its target alive.
    CdataPointer,
    /// `p.contents`; `ValueError` for a null pointer.
    CdataContents,
    /// An object over an item of a pointer or an array; an array checks the index.
    CdataItem,
    /// `len` of an array.
    CdataLength,
    /// `ctypes.sizeof` of an object.
    CdataSize,
    /// An object over a structure's field, of a class, at an offset.
    CdataField,
    /// The `value` of a `c_char`: `bytes` of its byte (FFI-10).
    CdataGetChar,
    /// Sets a `c_char` to the byte of `bytes`; `TypeError` for another length.
    CdataSetCharBytes,
    /// Sets a `c_char` to a byte given as an `int`; `TypeError` outside `range(256)`.
    CdataSetCharInt,
    /// The `value` of a `c_wchar`: a `str` of its character.
    CdataGetWideChar,
    /// Sets a `c_wchar`; `TypeError` for a `str` of another length than one.
    CdataSetWideChar,
    /// The `value` of a `c_wchar_p`: a `str`, or `None` for null.
    CdataGetWideText,
    /// Sets a `c_wchar_p`, which keeps a buffer of the code points alive.
    CdataSetWideText,
    /// The `value` of an array of `c_char`: its bytes to the first zero one.
    CdataCharsValue,
    /// The `raw` of an array of `c_char`: all its bytes.
    CdataCharsRaw,
    /// Assigns the `value` of an array of `c_char`; `ValueError` when too long.
    CdataSetCharsValue,
    /// Assigns the `raw` of an array of `c_char`; `ValueError` when too long.
    CdataSetCharsRaw,
    /// The `value` of an array of `c_wchar`: its characters to the first zero one.
    CdataWideCharsValue,
    /// Assigns the `value` of an array of `c_wchar`; `ValueError` when too long.
    CdataSetWideCharsValue,
    /// The buffer of `wchar_t` a `c_wchar_p` argument passes, as `bytes`.
    CtypesWideText,
    /// The byte of `bytes` for a `c_char` argument; `ctypes.ArgumentError` for another length.
    CtypesCharArgument,
    /// An `int` for a `c_char` argument; `ctypes.ArgumentError` outside `range(256)`.
    CtypesCharIntArgument,
    /// The code point of a `str` for a `c_wchar` argument; `ctypes.ArgumentError` for another length.
    CtypesWideCharArgument,
    /// The class `T * length` of a length known only when the program runs, made at its first
    /// use; `ValueError` for a negative length (FFI-10).
    CdataArrayClass,
    /// The class `POINTER(T)` of a class made while the program runs.
    CdataPointerClass,
    /// `ctypes.sizeof` of a class value.
    CdataClassSize,
    /// `T()` of a class value: a new object, every byte zero.
    CdataNewOf,
    /// `pointer(x)` of an object whose pointer class is made while the program runs.
    CdataPointerTo,
    /// Assigns `p.contents`, which keeps the new target alive.
    CdataSetContents,
    /// Copies an object's bytes into another, after checking they are of one shape; `TypeError`
    /// otherwise.
    CdataCopyChecked,
    /// Writes a pointer into a pointer item or field, after checking they are of one shape;
    /// `TypeError` otherwise.
    CdataSetPointerChecked,
    /// A slice of an array or a pointer: a list of its items' values.
    CdataSlice,
    /// A slice of an array or a pointer of `c_char`: `bytes`.
    CdataSliceBytes,
    /// A slice of an array or a pointer of `c_wchar`: a `str`.
    CdataSliceStr,
    /// `byref(x, offset)` as a value: a `CArgObject` that keeps `x` alive.
    CtypesByref,
    /// `cast(x, T)` of a `ctypes` object or `None`.
    CtypesCast,
    /// `cast(x, T)` of `bytes` or `None`.
    CtypesCastBytes,
    /// `cast(x, T)` of an `int` or `None`.
    CtypesCastAddress,
    /// `addressof(x)`: the address of the object's buffer.
    CtypesAddressOf,
    /// `create_string_buffer(init, size)` of `bytes`; `ValueError` when it does not fit.
    CtypesStringBuffer,
    /// `create_string_buffer(size)`: an array of `size` zero bytes.
    CtypesStringBufferSized,
    /// Assigns a structure's field that is an array of `c_char` from `bytes`; `ValueError`
    /// when they do not fit.
    CdataSetCharsField,
    /// Assigns a structure's field that is an array of `c_wchar` from a `str`; `ValueError`
    /// when it does not fit.
    CdataSetWideCharsField,
    /// The value of a bit field of a structure: bits of an integer, by their sign for a
    /// signed type (FFI-11).
    CdataGetBits,
    /// Writes a bit field's bits, wrapped to their width.
    CdataSetBits,
    /// `library._name`: the name a library's declaration gives, or `None` (FFI-09).
    CtypesLibraryName,
    /// A function pointer object of a class that holds a callback's address (FFI-06).
    CtypesCallback,
    /// The address a function pointer object holds, which a call goes to; `ValueError` when
    /// it is null.
    CtypesFunctionAddress,
}

/// The parameter types, result type and raising behaviour of a runtime function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeSignature {
    /// The parameter types, in order.
    pub parameters: &'static [TyirType],
    /// The result type.
    pub result: TyirType,
    /// True when the function may raise, so it is called with `invoke` (ADR-0004).
    pub may_raise: bool,
}

const fn signature(
    parameters: &'static [TyirType],
    result: TyirType,
    may_raise: bool,
) -> RuntimeSignature {
    RuntimeSignature {
        parameters,
        result,
        may_raise,
    }
}

/// Returns true when a value of `ty` may hold an object whose type object has slots a method
/// of the program fills: anything but a scalar and the runtime's own text, type, exception and
/// file objects.
fn holds_items(ty: TyirType) -> bool {
    use crate::types::{OptionalBase, TypeId};
    const OWN: [TypeId; 14] = [
        TypeId::STR,
        TypeId::BYTES,
        TypeId::BYTEARRAY,
        TypeId::EXCEPTION,
        TypeId::TYPE,
        TypeId::TRACEBACK,
        TypeId::RANGE,
        TypeId::MODULE,
        TypeId::TEXT_FILE,
        TypeId::TYPE_ALIAS,
        TypeId::VERSION_INFO,
        TypeId::NOT_IMPLEMENTED,
        TypeId::CDATA,
        TypeId::FUNCTION,
    ];
    match ty {
        TyirType::Bits | TyirType::Tuple(_) | TyirType::Optional(OptionalBase::Tuple(_)) => true,
        TyirType::Object(id) | TyirType::Optional(OptionalBase::Object(id)) => !OWN.contains(&id),
        _ => false,
    }
}

const INT_INT: &[TyirType] = &[TyirType::Int, TyirType::Int];
const FLOAT_FLOAT: &[TyirType] = &[TyirType::Float, TyirType::Float];

impl RuntimeFunction {
    /// Every runtime function.
    pub const ALL: [Self; 543] = [
        Self::IntFloorDivide,
        Self::IntModulo,
        Self::IntPower,
        Self::IntPowerModulo,
        Self::IntLeftShift,
        Self::IntRightShift,
        Self::IntTrueDivide,
        Self::IntToFloat,
        Self::IntAbsolute,
        Self::IntToStr,
        Self::IntFromStr,
        Self::CompareIntFloat,
        Self::FloatDivide,
        Self::FloatFloorDivide,
        Self::FloatModulo,
        Self::FloatPower,
        Self::FloatAbsolute,
        Self::FloatToInt,
        Self::FloatRatio,
        Self::FloatIsInteger,
        Self::FloatSame,
        Self::IntBitLength,
        Self::IntBitCount,
        Self::IntToBytes,
        Self::IntFromBytes,
        Self::FloatToStr,
        Self::FloatFromStr,
        Self::StrConcat,
        Self::StrRepeat,
        Self::StrIndex,
        Self::StrLength,
        Self::StrCompare,
        Self::StrRepr,
        Self::Chr,
        Self::Ord,
        Self::WriteStdout,
        Self::WriteStdoutChecked,
        Self::CheckStack,
        Self::RangeCheckStep,
        Self::NameError,
        Self::ClassAttributeError,
        Self::ModuleAttributeError,
        Self::ModuleImportError,
        Self::ListNew,
        Self::ListDerive,
        Self::ListAppend,
        Self::ListLength,
        Self::ListGet,
        Self::ListSet,
        Self::ListEqual,
        Self::ListContains,
        Self::ListRepr,
        Self::ListSlice,
        Self::StrSlice,
        Self::ListPop,
        Self::ListInsert,
        Self::ListExtend,
        Self::ListRemove,
        Self::ListIndex,
        Self::ListCount,
        Self::ListClear,
        Self::ListCopy,
        Self::ListReverse,
        Self::ListConcat,
        Self::ListRepeat,
        Self::ListCompare,
        Self::ListSort,
        Self::ListSortKeyed,
        Self::ListKeepExtreme,
        Self::ListExtreme,
        Self::ListSumInt,
        Self::ListSumBool,
        Self::ListSumFloat,
        Self::ListAny,
        Self::ListAll,
        Self::ZipUnequal,
        Self::FloatRound,
        Self::FloatRoundDigits,
        Self::IntRoundDigits,
        Self::StrContains,
        Self::TupleSeal,
        Self::StrSearch,
        Self::StrMatch,
        Self::StrMatchAny,
        Self::StrStrip,
        Self::StrRemoveAffix,
        Self::StrReplace,
        Self::StrPad,
        Self::StrZfill,
        Self::StrExpandtabs,
        Self::StrIsascii,
        Self::StrSplit,
        Self::StrSplitlines,
        Self::StrPartition,
        Self::StrJoin,
        Self::StrCase,
        Self::StrTest,
        Self::BytesConcat,
        Self::BytesRepeat,
        Self::BytesSlice,
        Self::BytesGet,
        Self::BytesLength,
        Self::BytesCompare,
        Self::BytesContains,
        Self::BytesContainsByte,
        Self::BytesZeros,
        Self::BytesOfByte,
        Self::SystemClock,
        Self::SystemClockNs,
        Self::SystemSleep,
        Self::SystemBrokenDown,
        Self::SystemZoneOf,
        Self::SystemMktime,
        Self::SystemStrftime,
        Self::SystemZoneInfo,
        Self::SystemZoneNames,
        Self::SystemUrandom,
        Self::SystemSha512,
        Self::SystemStat,
        Self::SystemFstat,
        Self::SystemGetcwd,
        Self::SystemReadlink,
        Self::SystemStrerror,
        Self::SystemGetenv,
        Self::SystemHome,
        Self::SystemListdir,
        Self::SystemMkdir,
        Self::SystemRmdir,
        Self::SystemUnlink,
        Self::SystemRename,
        Self::SystemTouch,
        Self::SystemCopy,
        Self::SystemDeepcopy,
        Self::BytesFromList,
        Self::BytesRepr,
        Self::BytearrayNew,
        Self::BytearrayFromBytes,
        Self::BytearrayFromList,
        Self::BytearrayAdopt,
        Self::BytearrayBuffer,
        Self::BytearrayToBytes,
        Self::BytearrayLength,
        Self::BytearrayGet,
        Self::BytearraySet,
        Self::BytearrayDelete,
        Self::BytearraySlice,
        Self::BytearraySetSlice,
        Self::BytearrayDeleteSlice,
        Self::BytearrayAppend,
        Self::BytearrayExtend,
        Self::BytearrayExtendList,
        Self::BytearrayInsert,
        Self::BytearrayPop,
        Self::BytearrayRemove,
        Self::BytearrayReverse,
        Self::BytearrayClear,
        Self::BytearrayCopy,
        Self::BytearrayConcat,
        Self::BytearrayRepeat,
        Self::BytearrayRepeatInPlace,
        Self::BytearrayContainsByte,
        Self::BytearrayRepr,
        Self::BytearrayConvertList,
        Self::StrEncode,
        Self::BytesDecode,
        Self::BytesSearch,
        Self::BytesMatch,
        Self::BytesMatchAny,
        Self::BytesSplit,
        Self::BytesSplitlines,
        Self::BytesPartition,
        Self::BytesJoin,
        Self::BytesStrip,
        Self::BytesRemoveAffix,
        Self::BytesReplace,
        Self::BytesPad,
        Self::BytesZfill,
        Self::BytesExpandtabs,
        Self::BytesIsascii,
        Self::BytesCase,
        Self::BytesTest,
        Self::BytesHex,
        Self::SetNew,
        Self::SetAdd,
        Self::SetContains,
        Self::SetDiscard,
        Self::SetRemove,
        Self::SetPop,
        Self::SetClear,
        Self::SetLength,
        Self::SetNext,
        Self::SetItem,
        Self::SetRepr,
        Self::SetCopy,
        Self::SetCompare,
        Self::SetExtend,
        Self::SetIntersect,
        Self::SetSubtract,
        Self::SetRemoveAll,
        Self::SetSymmetric,
        Self::SetToggle,
        Self::SetReplace,
        Self::SetRelation,
        Self::DictNew,
        Self::DictDerive,
        Self::DictSet,
        Self::DictFind,
        Self::DictContains,
        Self::DictGet,
        Self::DictGetOr,
        Self::DictKey,
        Self::DictValue,
        Self::DictPop,
        Self::DictPopOr,
        Self::DictPopitem,
        Self::DictSetdefault,
        Self::DictLength,
        Self::DictClear,
        Self::DictNext,
        Self::DictLastEntry,
        Self::DictPrevious,
        Self::DictCopy,
        Self::DictUpdate,
        Self::DictEqual,
        Self::DictRepr,
        Self::DictView,
        Self::DictViewDict,
        Self::DictViewContains,
        Self::DictViewLength,
        Self::DictViewText,
        Self::DictViewCombine,
        Self::DictViewCompare,
        Self::RangeLast,
        Self::InstanceText,
        Self::TypeText,
        Self::TypeName,
        Self::TypeAliasName,
        Self::TypeAliasModule,
        Self::TypeAliasNew,
        Self::ValueArity,
        Self::PrintCheck,
        Self::PrintText,
        Self::PrintFile,
        Self::PrintFlush,
        Self::MethodNew,
        Self::BuiltinMethodNew,
        Self::MethodOrFunction,
        Self::BoxInt,
        Self::BoxFloat,
        Self::BoxBool,
        Self::BoxNone,
        Self::UnboxInt,
        Self::UnboxFloat,
        Self::UnboxBool,
        Self::FreeVariableUnbound,
        Self::ExceptionNew,
        Self::ExceptionPartText,
        Self::ExceptionArgsLength,
        Self::ExceptionPartTruth,
        Self::ExceptionPartEqual,
        Self::ExceptionArgumentsMatch,
        Self::ExceptionArgumentsAddress,
        Self::ExceptionFromList,
        Self::ExceptionKeywords,
        Self::ExceptionArgumentsAll,
        Self::ExceptionArgumentsTuple,
        Self::OsErrorNew,
        Self::PercentDynamic,
        Self::ExceptionSetCause,
        Self::ExceptionThrow,
        Self::ExceptionHandled,
        Self::ExceptionClass,
        Self::ExceptionText,
        Self::ExceptionMatches,
        Self::ExceptionEnter,
        Self::ExceptionLeave,
        Self::ExceptionKeep,
        Self::ExceptionSetArguments,
        Self::IteratorNew,
        Self::IteratorReversed,
        Self::IterableIterator,
        Self::ZipMany,
        Self::IteratorStepper,
        Self::Iter,
        Self::IteratorAdvance,
        Self::GeneratorSend,
        Self::GeneratorThrow,
        Self::GeneratorClose,
        Self::GeneratorSetResult,
        Self::GeneratorHasResult,
        Self::GeneratorResult,
        Self::GeneratorDelegate,
        Self::Unpack,
        Self::CallName,
        Self::CallMerge,
        Self::CallCheck,
        Self::IteratorItem,
        Self::ObjectType,
        Self::ObjectRepr,
        Self::ObjectStr,
        Self::ObjectIsTrue,
        Self::IsInstance,
        Self::IntLength,
        Self::Traceback,
        Self::ListDelete,
        Self::ListDeleteSlice,
        Self::ListAssignSlice,
        Self::RangeNew,
        Self::RangeLength,
        Self::RangeBound,
        Self::RangeIndex,
        Self::RangeCount,
        Self::RangeGet,
        Self::RangeSlice,
        Self::RangeContains,
        Self::RangeContainsFloat,
        Self::RangeEqual,
        Self::FormatInt,
        Self::FormatBool,
        Self::FormatFloat,
        Self::FormatStr,
        Self::FormatOther,
        Self::FormatObject,
        Self::PercentInt,
        Self::PercentFloat,
        Self::PercentStr,
        Self::PercentChar,
        Self::PercentCharStr,
        Self::SysArgv,
        Self::SysStdout,
        Self::SysStdin,
        Self::SysVersionInfo,
        Self::NotImplemented,
        Self::OperandsUnsupported,
        Self::CastFailed,
        Self::AnyFailed,
        Self::AnyAttributeError,
        Self::AnyStoreError,
        Self::AnyUnaryError,
        Self::AnyGetItem,
        Self::AnySetItem,
        Self::AnyLength,
        Self::AnyContains,
        Self::AnyIterator,
        Self::AnyMethodFound,
        Self::AnyMethod,
        Self::AnyOrder,
        Self::AnyBuiltinError,
        Self::AnySliceBound,
        Self::AnyBinary,
        Self::AnySlice,
        Self::AnySum,
        Self::AnyDict,
        Self::AnyReversed,
        Self::AnySortKeyed,
        Self::AnyToContainer,
        Self::ContainerIs,
        Self::AnyAsIterator,
        Self::AnyCall,
        Self::AnyBind,
        Self::AnyDeleteItem,
        Self::AnyMerge,
        Self::AnyIsInstance,
        Self::AnyIsSubclass,
        Self::GuardFailed,
        Self::OrderingUnsupported,
        Self::SlotRaised,
        Self::SliceNew,
        Self::SliceBound,
        Self::SliceIndex,
        Self::SliceEqual,
        Self::ObjectHasTypeId,
        Self::ObjectsEqual,
        Self::SameFunction,
        Self::TypeDerivesFrom,
        Self::TypeDerivesFromAny,
        Self::CtypesFloatArgument,
        Self::SysGetRecursionLimit,
        Self::SysSetRecursionLimit,
        Self::SysStderr,
        Self::TextWrite,
        Self::TextFlush,
        Self::Open,
        Self::TextClose,
        Self::TextEnter,
        Self::TextRead,
        Self::TextReadline,
        Self::TextReadlines,
        Self::TextWritelines,
        Self::TextName,
        Self::TextMode,
        Self::TextFileno,
        Self::TextState,
        Self::TextSeek,
        Self::TextTell,
        Self::TextTruncate,
        Self::BinaryRead,
        Self::BinaryReadline,
        Self::BinaryReadlines,
        Self::BinaryWrite,
        Self::OpenDescriptor,
        Self::TextDescriptorName,
        Self::ListAppendMoved,
        Self::ListSetMoved,
        Self::ListInsertMoved,
        Self::SetAddMoved,
        Self::DictSetMoved,
        Self::Input,
        Self::MathAcos,
        Self::MathAcosh,
        Self::MathAsin,
        Self::MathAsinh,
        Self::MathAtan,
        Self::MathAtanh,
        Self::MathCbrt,
        Self::MathCos,
        Self::MathCosh,
        Self::MathErf,
        Self::MathErfc,
        Self::MathExp,
        Self::MathExp2,
        Self::MathExpm1,
        Self::MathLog1p,
        Self::MathSin,
        Self::MathSinh,
        Self::MathSqrt,
        Self::MathTan,
        Self::MathTanh,
        Self::MathLogFloat,
        Self::MathLog2Float,
        Self::MathLog10Float,
        Self::MathFabs,
        Self::MathDegrees,
        Self::MathRadians,
        Self::MathFloor,
        Self::MathCeil,
        Self::MathFrexpMantissa,
        Self::MathModfFraction,
        Self::MathModfIntegral,
        Self::MathUlp,
        Self::MathFrexpExponent,
        Self::MathIsfinite,
        Self::MathIsinf,
        Self::MathIsnan,
        Self::MathIsnormal,
        Self::MathIssubnormal,
        Self::MathSignbit,
        Self::MathAtan2,
        Self::MathCopysign,
        Self::MathFmod,
        Self::MathRemainder,
        Self::MathPow,
        Self::MathLogDivide,
        Self::MathFmax,
        Self::MathFmin,
        Self::MathFma,
        Self::MathLdexp,
        Self::MathNextafter,
        Self::MathIsclose,
        Self::MathHypot,
        Self::MathLogInt,
        Self::MathLog2Int,
        Self::MathLog10Int,
        Self::MathFactorial,
        Self::MathIsqrt,
        Self::MathPermAll,
        Self::MathComb,
        Self::MathPerm,
        Self::MathGcd,
        Self::MathLcm,
        Self::MathGcdList,
        Self::MathLcmList,
        Self::MathGamma,
        Self::MathLgamma,
        Self::MathFsum,
        Self::MathDist,
        Self::MathProdInt,
        Self::MathProdFloat,
        Self::MathProdMixed,
        Self::MathHasFloat,
        Self::HashValue,
        Self::MathSumprodInt,
        Self::MathSumprodFloat,
        Self::Ascii,
        Self::CdataNew,
        Self::CdataGetInt,
        Self::CdataSetInt,
        Self::CdataGetFloat,
        Self::CdataSetFloat,
        Self::CdataGetBool,
        Self::CdataSetBool,
        Self::CdataGetBytes,
        Self::CdataSetBytes,
        Self::CdataGetAddress,
        Self::CdataSetAddress,
        Self::CdataPointer,
        Self::CdataContents,
        Self::CdataItem,
        Self::CdataLength,
        Self::CdataSize,
        Self::CdataField,
        Self::CdataGetChar,
        Self::CdataSetCharBytes,
        Self::CdataSetCharInt,
        Self::CdataGetWideChar,
        Self::CdataSetWideChar,
        Self::CdataGetWideText,
        Self::CdataSetWideText,
        Self::CdataCharsValue,
        Self::CdataCharsRaw,
        Self::CdataSetCharsValue,
        Self::CdataSetCharsRaw,
        Self::CdataWideCharsValue,
        Self::CdataSetWideCharsValue,
        Self::CtypesWideText,
        Self::CtypesCharArgument,
        Self::CtypesCharIntArgument,
        Self::CtypesWideCharArgument,
        Self::CdataArrayClass,
        Self::CdataPointerClass,
        Self::CdataClassSize,
        Self::CdataNewOf,
        Self::CdataPointerTo,
        Self::CdataSetContents,
        Self::CdataCopyChecked,
        Self::CdataSetPointerChecked,
        Self::CdataSlice,
        Self::CdataSliceBytes,
        Self::CdataSliceStr,
        Self::CtypesByref,
        Self::CtypesCast,
        Self::CtypesCastBytes,
        Self::CtypesCastAddress,
        Self::CtypesAddressOf,
        Self::CtypesStringBuffer,
        Self::CtypesStringBufferSized,
        Self::CdataSetCharsField,
        Self::CdataSetWideCharsField,
        Self::CdataGetBits,
        Self::CdataSetBits,
        Self::CtypesLibraryName,
        Self::CtypesCallback,
        Self::CtypesFunctionAddress,
    ];

    /// Returns true when the function may call a type object's `equal`, `order`, `hash` or
    /// `truth` slot, which may run a method of the program that raises (CLS-22, ADR-0039): it
    /// takes an item word, a tuple, a container, an iterator or an instance.
    #[must_use]
    pub fn may_call_slots(self) -> bool {
        self.signature()
            .parameters
            .iter()
            .any(|parameter| holds_items(*parameter))
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one arm for each runtime function, a table"
    )]
    /// Returns the function's signature. Comparisons take the comparison as an `int` operand, numbered as `Comparison::code`.
    #[must_use]
    pub const fn signature(self) -> RuntimeSignature {
        use TyirType::{Bits, Bool, Float, Int, Unit};
        const STR: TyirType = TyirType::STR;
        const OPTIONAL_STR: TyirType = TyirType::Optional(crate::types::OptionalBase::Object(
            crate::types::TypeId::STR,
        ));
        const LIST: TyirType = TyirType::LIST;
        const BYTES: TyirType = TyirType::BYTES;
        const BYTEARRAY: TyirType = TyirType::BYTEARRAY;
        const SET: TyirType = TyirType::SET;
        const DICT: TyirType = TyirType::DICT;
        const VIEW: TyirType = TyirType::VIEW;
        const TYPE: TyirType = TyirType::TYPE;
        const EXCEPTION: TyirType = TyirType::EXCEPTION;
        const ITERATOR: TyirType = TyirType::ITERATOR;
        const CDATA: TyirType = TyirType::CDATA;
        const OPTIONAL_BYTES: TyirType = TyirType::Optional(crate::types::OptionalBase::Object(
            crate::types::TypeId::BYTES,
        ));
        const OPTIONAL_INT: TyirType = TyirType::Optional(crate::types::OptionalBase::Int);
        const OPTIONAL_CDATA: TyirType = TyirType::Optional(crate::types::OptionalBase::Object(
            crate::types::TypeId::CDATA,
        ));
        match self {
            Self::IntFloorDivide
            | Self::IntModulo
            | Self::IntPower
            | Self::IntLeftShift
            | Self::IntRightShift
            | Self::MathComb
            | Self::MathPerm => signature(INT_INT, Int, true),
            Self::IntPowerModulo => signature(&[Int, Int, Int], Int, true),
            Self::IntTrueDivide => signature(INT_INT, Float, true),
            Self::IntToFloat => signature(&[Int], Float, true),
            Self::IntAbsolute | Self::IntBitLength | Self::IntBitCount => {
                signature(&[Int], Int, false)
            }
            // CPython refuses to convert an int of more than 4300 digits (sys.int_info), and
            // `chr` refuses a code point outside Unicode.
            Self::IntToStr | Self::Chr => signature(&[Int], STR, true),
            Self::IntFromStr | Self::SystemMkdir | Self::CtypesWideCharArgument => {
                signature(&[STR, Int], Int, true)
            }
            Self::CompareIntFloat => signature(&[Int, Float, Int], Bool, false),
            Self::FloatSame => signature(FLOAT_FLOAT, Bool, false),
            Self::FloatDivide | Self::FloatFloorDivide | Self::FloatModulo | Self::FloatPower => {
                signature(FLOAT_FLOAT, Float, true)
            }
            Self::FloatAbsolute
            | Self::MathFabs
            | Self::MathDegrees
            | Self::MathRadians
            | Self::MathFloor
            | Self::MathCeil
            | Self::MathFrexpMantissa
            | Self::MathModfFraction
            | Self::MathModfIntegral
            | Self::MathUlp => signature(&[Float], Float, false),
            Self::FloatToInt | Self::FloatRound => signature(&[Float], Int, true),
            Self::FloatRatio => signature(&[Float, Int], Int, true),
            Self::IntToBytes => signature(&[Int, Int, STR, Bool], BYTES, true),
            Self::IntFromBytes => signature(&[BYTES, STR, Bool], Int, true),
            Self::FloatToStr => signature(&[Float], STR, false),
            Self::FloatFromStr => signature(&[STR], Float, true),
            Self::StrConcat => signature(&[STR, STR], STR, false),
            Self::StrRepeat | Self::StrIndex => signature(&[STR, Int], STR, true),
            Self::StrLength => signature(&[STR], Int, false),
            Self::StrCompare => signature(&[STR, STR, Int], Bool, false),
            Self::StrRepr | Self::Ascii => signature(&[STR], STR, false),
            Self::CdataNew => signature(&[Bits], CDATA, false),
            Self::CdataGetInt | Self::CdataLength | Self::CdataSize => {
                signature(&[CDATA], Int, false)
            }
            Self::CdataSetInt => signature(&[CDATA, Int], Unit, false),
            Self::CdataGetFloat => signature(&[CDATA], Float, false),
            Self::CdataSetFloat => signature(&[CDATA, Float], Unit, false),
            Self::CdataGetBool => signature(&[CDATA], Bool, false),
            Self::CdataSetBool => signature(&[CDATA, Bool], Unit, false),
            Self::CdataGetBytes => signature(&[CDATA], OPTIONAL_BYTES, false),
            Self::CdataSetBytes => signature(&[CDATA, OPTIONAL_BYTES], Unit, false),
            Self::CdataGetAddress => signature(&[CDATA], OPTIONAL_INT, false),
            Self::CdataSetAddress => signature(&[CDATA, OPTIONAL_INT], Unit, false),
            Self::CdataPointer => signature(&[Bits, CDATA], CDATA, false),
            Self::CdataField => signature(&[CDATA, Bits, Int], CDATA, false),
            Self::CdataContents => signature(&[CDATA], CDATA, true),
            Self::CdataItem => signature(&[CDATA, Int], CDATA, true),
            Self::CdataGetChar | Self::CdataCharsValue | Self::CdataCharsRaw => {
                signature(&[CDATA], BYTES, false)
            }
            Self::CdataSetCharBytes
            | Self::CdataSetCharsValue
            | Self::CdataSetCharsRaw
            | Self::CdataSetCharsField => signature(&[CDATA, BYTES], Unit, true),
            Self::CdataSetCharInt => signature(&[CDATA, Int], Unit, true),
            Self::CdataGetWideChar | Self::CdataWideCharsValue => signature(&[CDATA], STR, false),
            Self::CdataSetWideChar
            | Self::CdataSetWideCharsValue
            | Self::CdataSetWideCharsField => signature(&[CDATA, STR], Unit, true),
            Self::CdataGetBits => signature(&[CDATA, Bits, Int, Int, Int], Int, false),
            Self::CdataSetBits => signature(&[CDATA, Bits, Int, Int, Int, Int], Unit, false),
            Self::CtypesLibraryName => signature(&[TyirType::OPEN], OPTIONAL_STR, false),
            Self::CtypesCallback => signature(&[Bits, Bits], CDATA, false),
            Self::CtypesFunctionAddress => signature(&[CDATA], Bits, true),
            Self::CdataGetWideText => signature(&[CDATA], OPTIONAL_STR, false),
            Self::CdataSetWideText => signature(&[CDATA, OPTIONAL_STR], Unit, false),
            Self::CtypesWideText => signature(&[STR], BYTES, false),
            Self::CtypesCharArgument | Self::BytesGet => signature(&[BYTES, Int], Int, true),
            Self::CtypesCharIntArgument => signature(&[Int, Int], Int, true),
            Self::CdataArrayClass => signature(&[TYPE, Int], TYPE, true),
            Self::CdataPointerClass => signature(&[TYPE], TYPE, false),
            Self::CdataClassSize => signature(&[TYPE], Int, false),
            Self::CdataNewOf => signature(&[TYPE], CDATA, false),
            Self::CdataPointerTo => signature(&[CDATA], CDATA, false),
            Self::CdataSetContents => signature(&[CDATA, CDATA], Unit, false),
            Self::CdataCopyChecked => signature(&[CDATA, CDATA], Unit, true),
            Self::CdataSetPointerChecked => signature(&[CDATA, OPTIONAL_CDATA], Unit, true),
            Self::CdataSlice => signature(&[CDATA, Int, Int, Int, Int], LIST, true),
            Self::CdataSliceBytes => signature(&[CDATA, Int, Int, Int, Int], BYTES, true),
            Self::CdataSliceStr => signature(&[CDATA, Int, Int, Int, Int], STR, true),
            Self::CtypesByref => signature(&[CDATA, Int], CDATA, false),
            Self::CtypesCast => signature(&[TYPE, OPTIONAL_CDATA], CDATA, false),
            Self::CtypesCastBytes => signature(&[TYPE, OPTIONAL_BYTES], CDATA, false),
            Self::CtypesCastAddress => signature(&[TYPE, OPTIONAL_INT], CDATA, false),
            Self::CtypesAddressOf => signature(&[CDATA], Int, false),
            Self::CtypesStringBuffer => signature(&[TYPE, BYTES, OPTIONAL_INT], CDATA, true),
            Self::CtypesStringBufferSized => signature(&[TYPE, Int], CDATA, true),
            Self::Ord | Self::SystemRmdir | Self::SystemUnlink => signature(&[STR], Int, true),
            Self::WriteStdout => signature(&[STR], Unit, false),
            Self::CheckStack | Self::SlotRaised => signature(&[], Unit, true),
            Self::SliceNew => signature(&[Int, Int, Int], TyirType::SLICE, false),
            Self::SliceBound => signature(
                &[TyirType::SLICE, Int],
                TyirType::Optional(crate::types::OptionalBase::Int),
                false,
            ),
            Self::SliceIndex => signature(&[TyirType::SLICE, Int, Int], Int, true),
            Self::SliceEqual => signature(&[TyirType::SLICE, TyirType::SLICE], Bool, false),
            Self::ObjectHasTypeId => signature(&[Bits, Int], Bool, false),
            Self::ObjectsEqual
            | Self::SameFunction
            | Self::TypeDerivesFrom
            | Self::TypeDerivesFromAny => signature(&[Bits, Bits], Bool, false),
            Self::CtypesFloatArgument => signature(&[Int, Int], Float, true),
            Self::RangeCheckStep | Self::SysSetRecursionLimit => signature(&[Int], Unit, true),
            Self::NameError | Self::WriteStdoutChecked | Self::FreeVariableUnbound => {
                signature(&[STR], Unit, true)
            }
            Self::ModuleAttributeError | Self::ModuleImportError => {
                signature(&[TyirType::MODULE, STR, Int], Unit, true)
            }
            Self::ClassAttributeError => signature(&[STR, STR], Unit, true),
            Self::ListNew => signature(&[Int, Int, Bits], LIST, false),
            Self::ListDerive => signature(&[LIST, TYPE], LIST, false),
            Self::ListAppend | Self::ListAppendMoved => signature(&[LIST, Bits], Unit, false),
            Self::ListLength | Self::MathGcdList | Self::MathLcmList => {
                signature(&[LIST], Int, false)
            }
            Self::ListGet | Self::ListExtreme => signature(&[LIST, Int], Bits, true),
            Self::ListSet | Self::ListSetMoved => signature(&[LIST, Int, Bits], Unit, true),
            Self::ListEqual => signature(&[LIST, LIST], Bool, false),
            Self::ListContains => signature(&[LIST, Bits], Bool, false),
            Self::ListRepr => signature(&[LIST], STR, true),
            Self::ListSlice => signature(&[LIST, Int, Int, Int, Int], LIST, true),
            Self::StrSlice => signature(&[STR, Int, Int, Int, Int], STR, true),
            Self::ListPop => signature(&[LIST, Int, Int], Bits, true),
            Self::ListInsert | Self::ListInsertMoved => signature(&[LIST, Int, Bits], Unit, false),
            Self::ListExtend => signature(&[LIST, LIST], Unit, false),
            Self::ListRemove => signature(&[LIST, Bits], Unit, true),
            Self::ListIndex => signature(&[LIST, Bits], Int, true),
            Self::ListCount => signature(&[LIST, Bits], Int, false),
            Self::ListCopy => signature(&[LIST], LIST, false),
            Self::ListClear | Self::ListReverse | Self::TupleSeal => {
                signature(&[LIST], Unit, false)
            }
            Self::ListConcat => signature(&[LIST, LIST], LIST, false),
            Self::ListRepeat => signature(&[LIST, Int], LIST, true),
            Self::ListCompare => signature(&[LIST, LIST, Int], Bool, false),
            Self::ListSort => signature(&[LIST, Int], Unit, false),
            Self::ListSortKeyed => signature(&[LIST, LIST, Int], Unit, false),
            Self::ListKeepExtreme => signature(&[LIST, Bits, LIST, Bits, Int], Unit, false),
            Self::ListSumInt | Self::ListSumBool | Self::MathProdInt => {
                signature(&[LIST, Int], Int, false)
            }
            Self::ListSumFloat => signature(&[LIST, Float], Float, false),
            Self::ListAny | Self::ListAll | Self::MathHasFloat => signature(&[LIST], Bool, false),
            Self::ZipUnequal => signature(INT_INT, Unit, true),
            Self::FloatRoundDigits | Self::MathLdexp => signature(&[Float, Int], Float, true),
            Self::IntRoundDigits | Self::MathGcd | Self::MathLcm => signature(INT_INT, Int, false),
            Self::StrContains => signature(&[STR, STR], Bool, false),
            Self::StrSearch => signature(&[STR, STR, Int, Int, Int], Int, true),
            Self::StrMatch => signature(&[STR, STR, Int, Int, Int], Bool, false),
            Self::StrMatchAny => signature(&[STR, LIST, Int, Int, Int], Bool, false),
            Self::StrStrip | Self::StrRemoveAffix => signature(&[STR, STR, Int], STR, false),
            Self::StrReplace => signature(&[STR, STR, STR, Int], STR, false),
            Self::StrPad => signature(&[STR, Int, STR, Int], STR, true),
            Self::StrIsascii => signature(&[STR], Bool, false),
            Self::StrSplit => signature(&[STR, STR, Int, Int], LIST, true),
            Self::StrSplitlines => signature(&[STR, Int], LIST, false),
            Self::StrPartition => signature(&[STR, STR, Int], LIST, true),
            Self::StrJoin => signature(&[STR, LIST], STR, false),
            Self::StrZfill | Self::StrExpandtabs | Self::StrCase => {
                signature(&[STR, Int], STR, false)
            }
            Self::StrTest => signature(&[STR, Int], Bool, false),
            Self::BytesConcat => signature(&[BYTES, BYTES], BYTES, false),
            Self::BytesRepeat => signature(&[BYTES, Int], BYTES, true),
            Self::BytesSlice => signature(&[BYTES, Int, Int, Int, Int], BYTES, true),
            Self::BytesLength => signature(&[BYTES], Int, false),
            Self::BytesCompare => signature(&[BYTES, BYTES, Int], Bool, false),
            Self::BytesContains => signature(&[BYTES, BYTES], Bool, false),
            Self::BytesContainsByte => signature(&[BYTES, Int], Bool, true),
            Self::BytesZeros | Self::BytesOfByte | Self::SystemUrandom => {
                signature(&[Int], BYTES, true)
            }
            Self::SystemClock => signature(&[Int], Float, false),
            Self::SystemClockNs => signature(&[Int], Int, false),
            Self::SystemSleep => signature(&[Float], Unit, true),
            Self::SystemBrokenDown => signature(&[Float, Bool], TyirType::LIST, true),
            Self::SystemZoneOf => signature(&[Float, Bool], STR, true),
            Self::SystemMktime => signature(&[TyirType::LIST], Float, true),
            Self::SystemStrftime => signature(&[STR, TyirType::LIST, STR, Int], STR, true),
            Self::SystemZoneInfo | Self::SystemZoneNames => signature(&[], TyirType::LIST, false),
            Self::SystemSha512 => signature(&[BYTES], BYTES, false),
            Self::SystemStat => signature(&[STR, Bool], LIST, true),
            Self::SystemFstat => signature(&[Int, Bool], LIST, true),
            Self::SystemGetcwd => signature(&[], BYTES, true),
            Self::SystemReadlink => signature(&[STR], BYTES, true),
            Self::SystemStrerror => signature(&[Int], STR, false),
            Self::SystemGetenv | Self::SystemHome | Self::SystemListdir => {
                signature(&[STR], LIST, true)
            }
            Self::SystemRename => signature(&[STR, STR], Int, true),
            Self::SystemTouch => signature(&[STR, Int, Bool], Int, true),
            Self::SystemCopy => signature(&[TyirType::OPEN], TyirType::OPEN, true),
            Self::SystemDeepcopy => signature(
                &[
                    TyirType::OPEN,
                    TyirType::Optional(crate::types::OptionalBase::Object(
                        crate::types::TypeId::DICT,
                    )),
                ],
                TyirType::OPEN,
                true,
            ),
            Self::BytesFromList => signature(&[LIST], BYTES, true),
            Self::BytesRepr | Self::BytesHex => signature(&[BYTES], STR, false),
            Self::BytearrayNew => signature(&[Int], BYTEARRAY, true),
            Self::BytearrayFromBytes | Self::BytearrayAdopt => {
                signature(&[BYTES], BYTEARRAY, false)
            }
            Self::BytearrayFromList => signature(&[LIST], BYTEARRAY, true),
            Self::BytearrayBuffer => signature(&[BYTEARRAY], Bits, false),
            Self::BytearrayToBytes => signature(&[BYTEARRAY], BYTES, false),
            Self::BytearrayLength => signature(&[BYTEARRAY], Int, false),
            Self::BytearrayGet | Self::BytearrayPop => signature(&[BYTEARRAY, Int], Int, true),
            Self::BytearraySet | Self::BytearrayInsert => {
                signature(&[BYTEARRAY, Int, Int], Unit, true)
            }
            Self::BytearrayDelete
            | Self::BytearrayAppend
            | Self::BytearrayRemove
            | Self::BytearrayRepeatInPlace => signature(&[BYTEARRAY, Int], Unit, true),
            Self::BytearraySlice => signature(&[BYTEARRAY, Int, Int, Int, Int], BYTEARRAY, true),
            Self::BytearraySetSlice => {
                signature(&[BYTEARRAY, Int, Int, Int, Int, BYTES], Unit, true)
            }
            Self::BytearrayDeleteSlice => signature(&[BYTEARRAY, Int, Int, Int, Int], Unit, true),
            Self::BytearrayExtend => signature(&[BYTEARRAY, BYTES], Unit, false),
            Self::BytearrayExtendList => signature(&[BYTEARRAY, LIST], Unit, true),
            Self::BytearrayReverse | Self::BytearrayClear => signature(&[BYTEARRAY], Unit, false),
            Self::BytearrayCopy => signature(&[BYTEARRAY], BYTEARRAY, false),
            Self::BytearrayConcat => signature(&[BYTEARRAY, BYTES], BYTEARRAY, false),
            Self::BytearrayRepeat => signature(&[BYTEARRAY, Int], BYTEARRAY, true),
            Self::BytearrayContainsByte => signature(&[BYTEARRAY, Int], Bool, true),
            Self::BytearrayRepr => signature(&[BYTEARRAY], STR, false),
            Self::BytearrayConvertList => signature(&[LIST], Unit, false),
            Self::SetNew => signature(&[Int, Bits], SET, false),
            Self::SetAdd
            | Self::SetAddMoved
            | Self::SetDiscard
            | Self::SetRemoveAll
            | Self::SetToggle => signature(&[SET, Bits], Unit, false),
            Self::SetContains => signature(&[SET, Bits], Bool, false),
            Self::SetRemove => signature(&[SET, Bits], Unit, true),
            Self::SetPop => signature(&[SET], Bits, true),
            Self::SetClear => signature(&[SET], Unit, false),
            Self::SetLength => signature(&[SET], Int, false),
            Self::SetNext => signature(&[SET, Int, Int], Int, true),
            Self::SetItem => signature(&[SET, Int], Bits, false),
            Self::SetRepr => signature(&[SET], STR, true),
            Self::SetCopy => signature(&[SET], SET, false),
            Self::SetCompare => signature(&[SET, SET, Int], Bool, false),
            Self::SetExtend => signature(&[SET, Bits, Bits], Unit, false),
            Self::SetIntersect | Self::SetSubtract | Self::SetSymmetric => {
                signature(&[SET, Bits], SET, false)
            }
            Self::SetReplace => signature(&[SET, SET], Unit, false),
            Self::SetRelation => signature(&[SET, Bits, Int], Bool, false),
            Self::DictNew => signature(&[Int, Bits, Int, Bits, Int], DICT, false),
            Self::DictDerive => signature(&[DICT, TYPE], DICT, false),
            Self::DictSet | Self::DictSetMoved => signature(&[DICT, Bits, Bits], Unit, false),
            Self::DictFind => signature(&[DICT, Bits], Int, false),
            Self::DictContains => signature(&[DICT, Bits], Bool, false),
            Self::DictGet | Self::DictPop => signature(&[DICT, Bits], Bits, true),
            Self::DictGetOr | Self::DictPopOr | Self::DictSetdefault => {
                signature(&[DICT, Bits, Bits], Bits, false)
            }
            Self::DictKey | Self::DictValue => signature(&[DICT, Int], Bits, false),
            Self::DictPopitem => signature(&[DICT], Int, true),
            Self::DictLength | Self::DictLastEntry => signature(&[DICT], Int, false),
            Self::DictClear => signature(&[DICT], Unit, false),
            Self::DictNext => signature(&[DICT, Int, Int, Int], Int, true),
            Self::DictPrevious => signature(&[DICT, Int, Int], Int, true),
            Self::DictCopy => signature(&[DICT], DICT, false),
            Self::DictUpdate => signature(&[DICT, Bits], Unit, false),
            Self::DictEqual => signature(&[DICT, DICT], Bool, false),
            Self::DictRepr => signature(&[DICT], STR, true),
            Self::DictView => signature(&[DICT, Int], VIEW, false),
            Self::DictViewDict => signature(&[VIEW], DICT, false),
            Self::DictViewContains => signature(&[VIEW, Bits, Bits], Bool, false),
            Self::DictViewLength => signature(&[VIEW], Int, false),
            Self::DictViewText => signature(&[VIEW], STR, true),
            Self::DictViewCombine => signature(&[Bits, Bits, Int, SET], Unit, false),
            Self::DictViewCompare => signature(&[Bits, Bits, Int, Int, Bits], Bool, false),
            Self::RangeLast => signature(&[Int, Int, Int], Int, false),
            Self::InstanceText => signature(&[Bits], STR, false),
            Self::TypeText | Self::TypeName => signature(&[TYPE], STR, false),
            Self::TypeAliasName | Self::TypeAliasModule => {
                signature(&[TyirType::TYPE_ALIAS], STR, false)
            }
            Self::TypeAliasNew => signature(&[TyirType::TYPE_ALIAS], TyirType::TYPE_ALIAS, false),
            Self::ValueArity => signature(&[Bits, Int, Int], Unit, true),
            Self::PrintCheck => signature(&[DICT], Unit, true),
            Self::PrintText => signature(&[DICT, STR, STR], STR, false),
            Self::PrintFile => signature(&[DICT], TyirType::TEXT_FILE, false),
            Self::PrintFlush => signature(&[DICT], Bool, false),
            Self::MethodNew | Self::BuiltinMethodNew => {
                signature(&[Bits, Bits], TyirType::FUNCTION, false)
            }
            Self::MethodOrFunction => signature(&[Bits, Bits, Bool], TyirType::FUNCTION, false),
            Self::BoxInt => signature(&[Int], TyirType::UNION, false),
            Self::BoxFloat => signature(&[Float], TyirType::UNION, false),
            Self::BoxBool => signature(&[Bool], TyirType::UNION, false),
            Self::BoxNone => signature(&[], TyirType::UNION, false),
            Self::UnboxInt => signature(&[TyirType::UNION], Int, false),
            Self::UnboxFloat => signature(&[TyirType::UNION], Float, false),
            Self::UnboxBool => signature(&[TyirType::UNION], Bool, false),
            Self::ExceptionNew | Self::OsErrorNew => {
                signature(&[TYPE, Bits, Bits], EXCEPTION, false)
            }
            Self::PercentDynamic => signature(&[STR, Bits, Bits, Int], STR, true),
            Self::ExceptionPartText => signature(&[EXCEPTION, Int, Int], STR, true),
            Self::ExceptionArgsLength => signature(&[EXCEPTION], Int, false),
            Self::ExceptionPartTruth => signature(&[EXCEPTION, Int], Bool, false),
            Self::ExceptionPartEqual => signature(&[EXCEPTION, Int, Bits, Bits], Bool, false),
            Self::ExceptionArgumentsMatch => signature(&[EXCEPTION, Bits, Int], Bool, false),
            Self::ExceptionFromList => signature(&[TYPE, LIST], EXCEPTION, false),
            Self::ExceptionKeywords => signature(&[TYPE, DICT], Unit, true),
            Self::ExceptionArgumentsAll => signature(&[EXCEPTION, Int, Bits], Bool, false),
            Self::ExceptionArgumentsTuple => signature(&[EXCEPTION, Int, Bits], LIST, false),
            Self::ExceptionSetCause | Self::ExceptionKeep => {
                signature(&[EXCEPTION, Bits], Unit, false)
            }
            Self::ExceptionThrow => signature(&[EXCEPTION], Unit, true),
            Self::ExceptionHandled => signature(&[], EXCEPTION, false),
            Self::ExceptionClass => signature(&[EXCEPTION], TYPE, false),
            Self::ExceptionText => signature(&[EXCEPTION, Int], STR, true),
            Self::ExceptionMatches => signature(&[EXCEPTION, TYPE], Bool, false),
            // The exception handled before is null or borrowed, so it travels as bits and is
            // never counted.
            Self::ExceptionEnter | Self::ExceptionArgumentsAddress => {
                signature(&[EXCEPTION], Bits, false)
            }
            Self::ExceptionLeave => signature(&[Bits], Unit, false),
            Self::ExceptionSetArguments => signature(&[EXCEPTION, Bits, Bits], Unit, false),
            Self::IteratorNew => signature(&[Bits, Int, Bits], ITERATOR, false),
            Self::IteratorReversed => signature(&[TyirType::ITERABLE, Bits], ITERATOR, false),
            // An instance's `__iter__` may raise (TYP-20).
            Self::IterableIterator | Self::Iter => {
                signature(&[TyirType::ITERABLE, Bits], ITERATOR, true)
            }
            Self::ZipMany => signature(&[LIST, Int, Bits, Bool], ITERATOR, true),
            Self::IteratorStepper => signature(&[ITERATOR], ITERATOR, false),
            Self::IteratorAdvance => signature(&[ITERATOR, Int], Bool, true),
            Self::GeneratorSend => signature(&[TyirType::GENERATOR, Bits, Bool], Bool, true),
            Self::GeneratorThrow => signature(&[TyirType::GENERATOR, EXCEPTION], Bool, true),
            Self::GeneratorClose => signature(&[TyirType::GENERATOR], Unit, true),
            Self::GeneratorSetResult => signature(&[TyirType::GENERATOR, Bits], Unit, false),
            Self::GeneratorHasResult => signature(&[ITERATOR], Bool, false),
            Self::GeneratorResult => signature(&[ITERATOR], Bits, true),
            Self::GeneratorDelegate => {
                signature(&[TyirType::GENERATOR, ITERATOR, Bool], Bool, true)
            }
            Self::Unpack => signature(&[Bits, Int, Bits, Int, Int, Bool], LIST, true),
            Self::CallName => signature(&[STR, DICT, STR], Unit, true),
            Self::CallMerge => signature(&[STR, DICT, DICT, DICT, Bits], Unit, true),
            Self::CallCheck => signature(&[STR, Int, Bits], Unit, true),
            Self::IteratorItem => signature(&[ITERATOR], Bits, false),
            Self::ObjectType => signature(&[Bits], TYPE, false),
            Self::ObjectRepr | Self::ObjectStr => signature(&[Bits], STR, true),
            Self::ObjectIsTrue => signature(&[Bits], Bool, false),
            Self::IsInstance => signature(&[Bits, TYPE], Bool, false),
            Self::IntLength => signature(&[Int], Int, true),
            Self::Traceback => signature(&[], TyirType::TRACEBACK, false),
            Self::ListDelete => signature(&[LIST, Int], Unit, true),
            Self::ListDeleteSlice => signature(&[LIST, Int, Int, Int, Int], Unit, true),
            Self::ListAssignSlice => signature(&[LIST, Int, Int, Int, Int, LIST], Unit, true),
            Self::RangeNew => signature(&[Int, Int, Int], TyirType::RANGE, true),
            Self::RangeLength => signature(&[TyirType::RANGE], Int, true),
            Self::RangeBound | Self::RangeCount => signature(&[TyirType::RANGE, Int], Int, false),
            Self::RangeIndex | Self::RangeGet => signature(&[TyirType::RANGE, Int], Int, true),
            Self::RangeSlice => signature(
                &[TyirType::RANGE, Int, Int, Int, Int],
                TyirType::RANGE,
                true,
            ),
            Self::RangeContains => signature(&[TyirType::RANGE, Int], Bool, false),
            Self::RangeContainsFloat => signature(&[TyirType::RANGE, Float], Bool, false),
            Self::RangeEqual => signature(&[TyirType::RANGE, TyirType::RANGE], Bool, false),
            Self::FormatInt | Self::FormatBool => signature(&[Int, STR], STR, true),
            Self::PercentChar => signature(&[Int, STR, STR], STR, true),
            Self::FormatFloat => signature(&[Float, STR], STR, true),
            Self::FormatStr | Self::PercentStr => signature(&[STR, STR], STR, true),
            Self::FormatOther | Self::PercentCharStr => signature(&[STR, STR, STR], STR, true),
            Self::FormatObject => signature(&[TyirType::UNION, STR], STR, true),
            Self::PercentInt => signature(&[Int, STR, Int], STR, true),
            Self::SysArgv => signature(&[], LIST, false),
            Self::SysVersionInfo => signature(&[], TyirType::VERSION_INFO, false),
            Self::NotImplemented => signature(&[], TyirType::NOT_IMPLEMENTED, false),
            Self::OperandsUnsupported | Self::OrderingUnsupported => {
                signature(&[STR, TYPE, TYPE], Unit, true)
            }
            Self::AnyAttributeError => signature(&[TYPE, Bits, STR], Unit, true),
            Self::AnyStoreError => signature(&[TYPE, STR], Unit, true),
            Self::AnyBuiltinError => signature(&[STR, TYPE, TYPE], Unit, true),
            Self::AnySliceBound => signature(&[TyirType::UNION], OPTIONAL_INT, true),
            Self::AnySlice => signature(&[TyirType::UNION; 4], TyirType::UNION, true),
            Self::AnySum => signature(&[TyirType::UNION; 3], TyirType::UNION, true),
            Self::AnyDict => signature(&[TyirType::UNION], DICT, true),
            Self::AnyReversed => signature(&[TyirType::UNION], TyirType::UNION, true),
            Self::AnyToContainer => signature(
                &[TyirType::UNION, STR, TyirType::LIST],
                TyirType::UNION,
                true,
            ),
            Self::ContainerIs => signature(&[Bits, STR, TyirType::LIST], Bool, false),
            Self::AnySortKeyed => signature(
                &[TyirType::UNION, TyirType::UNION, TyirType::LIST],
                TyirType::UNION,
                true,
            ),
            Self::AnyBinary => signature(
                &[TyirType::UNION, TyirType::UNION, STR],
                TyirType::UNION,
                true,
            ),
            Self::AnyGetItem | Self::AnyMerge | Self::AnyIsInstance | Self::AnyIsSubclass => {
                signature(&[TyirType::UNION, TyirType::UNION], TyirType::UNION, true)
            }
            Self::AnySetItem => signature(
                &[TyirType::UNION, TyirType::UNION, TyirType::UNION],
                TyirType::Bool,
                true,
            ),
            Self::AnyLength => signature(&[TyirType::UNION], Int, true),
            Self::AnyCall => signature(
                &[TyirType::UNION, TyirType::LIST, TyirType::DICT],
                TyirType::UNION,
                true,
            ),
            Self::AnyBind => signature(
                &[STR, TyirType::LIST, TyirType::DICT, TyirType::LIST],
                TyirType::LIST,
                true,
            ),
            Self::AnyIterator | Self::AnyAsIterator => {
                signature(&[TyirType::UNION], TyirType::ITERATOR, true)
            }
            Self::AnyMethodFound => signature(&[STR, TyirType::UNION], Unit, true),
            Self::AnyOrder => signature(
                &[TyirType::UNION, TyirType::UNION, Int],
                TyirType::Bool,
                true,
            ),
            Self::AnyMethod => signature(
                &[STR, TyirType::UNION, TyirType::LIST, TyirType::DICT],
                TyirType::UNION,
                true,
            ),
            Self::AnyContains | Self::AnyDeleteItem => {
                signature(&[TyirType::UNION, TyirType::UNION], TyirType::Bool, true)
            }
            Self::CastFailed | Self::AnyFailed | Self::AnyUnaryError => {
                signature(&[STR, TYPE], Unit, true)
            }
            Self::GuardFailed => signature(&[STR, TYPE, TyirType::Bool], Unit, true),
            Self::SysStdout | Self::SysStderr | Self::SysStdin => {
                signature(&[], TyirType::TEXT_FILE, false)
            }
            Self::SysGetRecursionLimit => signature(&[], Int, false),
            Self::TextWrite => signature(&[TyirType::TEXT_FILE, STR], Int, true),
            Self::TextFlush | Self::TextClose | Self::TextEnter => {
                signature(&[TyirType::TEXT_FILE], Unit, true)
            }
            Self::Open => signature(
                &[STR, STR, Int, Int, STR, OPTIONAL_STR],
                TyirType::TEXT_FILE,
                true,
            ),
            Self::TextRead | Self::TextReadline => {
                signature(&[TyirType::TEXT_FILE, Int], STR, true)
            }
            Self::TextReadlines | Self::BinaryReadlines => {
                signature(&[TyirType::TEXT_FILE], LIST, true)
            }
            Self::TextWritelines => signature(&[TyirType::TEXT_FILE, LIST], Unit, true),
            Self::TextName | Self::TextMode => signature(&[TyirType::TEXT_FILE], STR, false),
            Self::TextFileno | Self::TextTell => signature(&[TyirType::TEXT_FILE], Int, true),
            Self::TextState => signature(&[TyirType::TEXT_FILE, Int], Bool, true),
            Self::BinaryRead | Self::BinaryReadline => {
                signature(&[TyirType::TEXT_FILE, Int], BYTES, true)
            }
            Self::BinaryWrite => signature(&[TyirType::TEXT_FILE, BYTES], Int, true),
            Self::OpenDescriptor => signature(
                &[Int, STR, Int, Int, STR, OPTIONAL_STR],
                TyirType::TEXT_FILE,
                true,
            ),
            Self::TextDescriptorName => signature(&[TyirType::TEXT_FILE], Int, false),
            Self::TextSeek | Self::TextTruncate => {
                signature(&[TyirType::TEXT_FILE, Int, Int], Int, true)
            }
            Self::Input => signature(&[STR], STR, true),
            Self::MathAcos
            | Self::MathAcosh
            | Self::MathAsin
            | Self::MathAsinh
            | Self::MathAtan
            | Self::MathAtanh
            | Self::MathCbrt
            | Self::MathCos
            | Self::MathCosh
            | Self::MathErf
            | Self::MathErfc
            | Self::MathExp
            | Self::MathExp2
            | Self::MathExpm1
            | Self::MathLog1p
            | Self::MathSin
            | Self::MathSinh
            | Self::MathSqrt
            | Self::MathTan
            | Self::MathTanh
            | Self::MathLogFloat
            | Self::MathLog2Float
            | Self::MathLog10Float
            | Self::MathGamma
            | Self::MathLgamma => signature(&[Float], Float, true),
            Self::MathFrexpExponent => signature(&[Float], Int, false),
            Self::MathIsfinite
            | Self::MathIsinf
            | Self::MathIsnan
            | Self::MathIsnormal
            | Self::MathIssubnormal
            | Self::MathSignbit
            | Self::FloatIsInteger => signature(&[Float], Bool, false),
            Self::MathAtan2
            | Self::MathCopysign
            | Self::MathFmod
            | Self::MathRemainder
            | Self::MathPow
            | Self::MathLogDivide => signature(FLOAT_FLOAT, Float, true),
            Self::MathFmax | Self::MathFmin => signature(FLOAT_FLOAT, Float, false),
            Self::MathFma => signature(&[Float, Float, Float], Float, true),
            Self::MathNextafter => signature(&[Float, Float, Int], Float, true),
            Self::MathIsclose => signature(&[Float, Float, Float, Float], Bool, true),
            Self::MathHypot => signature(&[LIST], Float, false),
            Self::MathFsum => signature(&[LIST], Float, true),
            Self::MathDist | Self::MathSumprodFloat => signature(&[LIST, LIST], Float, true),
            Self::MathProdFloat => signature(&[LIST, Float], Float, true),
            Self::MathProdMixed => signature(&[LIST, Int], Float, true),
            Self::HashValue => signature(&[Int, Bits, Bits], Int, false),
            Self::MathSumprodInt => signature(&[LIST, LIST], Int, true),
            Self::MathLogInt | Self::MathLog2Int | Self::MathLog10Int => {
                signature(&[Int], Float, true)
            }
            Self::MathFactorial | Self::MathIsqrt | Self::MathPermAll => {
                signature(&[Int], Int, true)
            }
            Self::PercentFloat => signature(&[Float, STR, Int], STR, true),
            Self::StrEncode => signature(&[STR, Int, Int], BYTES, true),
            Self::BytesDecode => signature(&[BYTES, Int, Int], STR, true),
            Self::BytesSearch => signature(&[BYTES, BYTES, Int, Int, Int], Int, true),
            Self::BytesMatch => signature(&[BYTES, BYTES, Int, Int, Int], Bool, false),
            Self::BytesMatchAny => signature(&[BYTES, LIST, Int, Int, Int], Bool, false),
            Self::BytesSplit => signature(&[BYTES, BYTES, Int, Int], LIST, true),
            Self::BytesSplitlines => signature(&[BYTES, Int], LIST, false),
            Self::BytesPartition => signature(&[BYTES, BYTES, Int], LIST, true),
            Self::BytesJoin => signature(&[BYTES, LIST], BYTES, false),
            Self::BytesReplace => signature(&[BYTES, BYTES, BYTES, Int], BYTES, false),
            Self::BytesPad => signature(&[BYTES, Int, BYTES, Int], BYTES, true),
            Self::BytesIsascii => signature(&[BYTES], Bool, false),
            Self::BytesTest => signature(&[BYTES, Int], Bool, false),
            Self::BytesStrip | Self::BytesRemoveAffix => {
                signature(&[BYTES, BYTES, Int], BYTES, false)
            }
            Self::BytesZfill | Self::BytesExpandtabs | Self::BytesCase => {
                signature(&[BYTES, Int], BYTES, false)
            }
        }
    }

    /// Returns the name after `typy_rt_`, such as `int_floor_divide`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "one arm for each runtime function, a table"
    )]
    pub const fn name(self) -> &'static str {
        match self {
            Self::IntFloorDivide => "int_floor_divide",
            Self::IntModulo => "int_modulo",
            Self::IntPower => "int_power",
            Self::IntPowerModulo => "int_power_modulo",
            Self::IntLeftShift => "int_left_shift",
            Self::IntRightShift => "int_right_shift",
            Self::IntTrueDivide => "int_true_divide",
            Self::IntToFloat => "int_to_float",
            Self::IntAbsolute => "int_absolute",
            Self::IntToStr => "int_to_str",
            Self::IntFromStr => "int_from_str",
            Self::CompareIntFloat => "compare_int_float",
            Self::FloatDivide => "float_divide",
            Self::FloatFloorDivide => "float_floor_divide",
            Self::FloatModulo => "float_modulo",
            Self::FloatPower => "float_power",
            Self::FloatAbsolute => "float_absolute",
            Self::FloatToInt => "float_to_int",
            Self::FloatRatio => "float_ratio",
            Self::FloatIsInteger => "float_is_integer",
            Self::FloatSame => "float_same",
            Self::IntBitLength => "int_bit_length",
            Self::IntBitCount => "int_bit_count",
            Self::IntToBytes => "int_to_bytes",
            Self::IntFromBytes => "int_from_bytes",
            Self::FloatToStr => "float_to_str",
            Self::FloatFromStr => "float_from_str",
            Self::StrConcat => "str_concat",
            Self::StrRepeat => "str_repeat",
            Self::StrIndex => "str_index",
            Self::StrLength => "str_length",
            Self::StrCompare => "str_compare",
            Self::StrRepr => "str_repr",
            Self::Chr => "chr",
            Self::Ord => "ord",
            Self::WriteStdout => "write_stdout",
            Self::WriteStdoutChecked => "write_stdout_checked",
            Self::CheckStack => "check_stack",
            Self::RangeCheckStep => "range_check_step",
            Self::NameError => "name_error",
            Self::ModuleAttributeError => "module_attribute_error",
            Self::ClassAttributeError => "class_attribute_error",
            Self::ModuleImportError => "module_import_error",
            Self::ListNew => "list_new",
            Self::ListDerive => "list_derive",
            Self::ListAppend => "list_append",
            Self::ListLength => "list_length",
            Self::ListGet => "list_get",
            Self::ListSet => "list_set",
            Self::ListEqual => "list_equal",
            Self::ListContains => "list_contains",
            Self::ListRepr => "list_repr",
            Self::ListSlice => "list_slice",
            Self::StrSlice => "str_slice",
            Self::ListPop => "list_pop",
            Self::ListInsert => "list_insert",
            Self::ListExtend => "list_extend",
            Self::ListRemove => "list_remove",
            Self::ListIndex => "list_index",
            Self::ListCount => "list_count",
            Self::ListClear => "list_clear",
            Self::ListCopy => "list_copy",
            Self::ListReverse => "list_reverse",
            Self::ListConcat => "list_concat",
            Self::ListRepeat => "list_repeat",
            Self::ListCompare => "list_compare",
            Self::ListSort => "list_sort",
            Self::ListSortKeyed => "list_sort_keyed",
            Self::ListKeepExtreme => "list_keep_extreme",
            Self::ListExtreme => "list_extreme",
            Self::ListSumInt => "list_sum_int",
            Self::ListSumBool => "list_sum_bool",
            Self::ListSumFloat => "list_sum_float",
            Self::ListAny => "list_any",
            Self::ListAll => "list_all",
            Self::ZipUnequal => "zip_unequal",
            Self::FloatRound => "float_round",
            Self::FloatRoundDigits => "float_round_digits",
            Self::IntRoundDigits => "int_round_digits",
            Self::StrContains => "str_contains",
            Self::TupleSeal => "tuple_seal",
            Self::StrSearch => "str_search",
            Self::StrMatch => "str_match",
            Self::StrMatchAny => "str_match_any",
            Self::StrStrip => "str_strip",
            Self::StrRemoveAffix => "str_remove_affix",
            Self::StrReplace => "str_replace",
            Self::StrPad => "str_pad",
            Self::StrZfill => "str_zfill",
            Self::StrExpandtabs => "str_expandtabs",
            Self::StrIsascii => "str_isascii",
            Self::StrSplit => "str_split",
            Self::StrSplitlines => "str_splitlines",
            Self::StrPartition => "str_partition",
            Self::StrJoin => "str_join",
            Self::StrCase => "str_case",
            Self::StrTest => "str_test",
            Self::BytesConcat => "bytes_concat",
            Self::BytesRepeat => "bytes_repeat",
            Self::BytesSlice => "bytes_slice",
            Self::BytesGet => "bytes_get",
            Self::BytesLength => "bytes_length",
            Self::BytesCompare => "bytes_compare",
            Self::BytesContains => "bytes_contains",
            Self::BytesContainsByte => "bytes_contains_byte",
            Self::BytesZeros => "bytes_zeros",
            Self::BytesOfByte => "bytes_of_byte",
            Self::SystemClock => "system_clock",
            Self::SystemClockNs => "system_clock_ns",
            Self::SystemSleep => "system_sleep",
            Self::SystemBrokenDown => "system_broken_down",
            Self::SystemZoneOf => "system_zone_of",
            Self::SystemMktime => "system_mktime",
            Self::SystemStrftime => "system_strftime",
            Self::SystemZoneInfo => "system_zone_info",
            Self::SystemZoneNames => "system_zone_names",
            Self::SystemUrandom => "system_urandom",
            Self::SystemSha512 => "system_sha512",
            Self::SystemStat => "system_stat",
            Self::SystemFstat => "system_fstat",
            Self::SystemGetcwd => "system_getcwd",
            Self::SystemReadlink => "system_readlink",
            Self::SystemStrerror => "system_strerror",
            Self::SystemGetenv => "system_getenv",
            Self::SystemHome => "system_home",
            Self::SystemListdir => "system_listdir",
            Self::SystemMkdir => "system_mkdir",
            Self::SystemRmdir => "system_rmdir",
            Self::SystemUnlink => "system_unlink",
            Self::SystemRename => "system_rename",
            Self::SystemTouch => "system_touch",
            Self::SystemCopy => "system_copy",
            Self::SystemDeepcopy => "system_deepcopy",
            Self::BytesFromList => "bytes_from_list",
            Self::BytesRepr => "bytes_repr",
            Self::BytearrayNew => "bytearray_new",
            Self::BytearrayFromBytes => "bytearray_from_bytes",
            Self::BytearrayFromList => "bytearray_from_list",
            Self::BytearrayAdopt => "bytearray_adopt",
            Self::BytearrayBuffer => "bytearray_buffer",
            Self::BytearrayToBytes => "bytearray_to_bytes",
            Self::BytearrayLength => "bytearray_length",
            Self::BytearrayGet => "bytearray_get",
            Self::BytearraySet => "bytearray_set",
            Self::BytearrayDelete => "bytearray_delete",
            Self::BytearraySlice => "bytearray_slice",
            Self::BytearraySetSlice => "bytearray_set_slice",
            Self::BytearrayDeleteSlice => "bytearray_delete_slice",
            Self::BytearrayAppend => "bytearray_append",
            Self::BytearrayExtend => "bytearray_extend",
            Self::BytearrayExtendList => "bytearray_extend_list",
            Self::BytearrayInsert => "bytearray_insert",
            Self::BytearrayPop => "bytearray_pop",
            Self::BytearrayRemove => "bytearray_remove",
            Self::BytearrayReverse => "bytearray_reverse",
            Self::BytearrayClear => "bytearray_clear",
            Self::BytearrayCopy => "bytearray_copy",
            Self::BytearrayConcat => "bytearray_concat",
            Self::BytearrayRepeat => "bytearray_repeat",
            Self::BytearrayRepeatInPlace => "bytearray_repeat_in_place",
            Self::BytearrayContainsByte => "bytearray_contains_byte",
            Self::BytearrayRepr => "bytearray_repr",
            Self::BytearrayConvertList => "bytearray_convert_list",
            Self::StrEncode => "str_encode",
            Self::BytesDecode => "bytes_decode",
            Self::BytesSearch => "bytes_search",
            Self::BytesMatch => "bytes_match",
            Self::BytesMatchAny => "bytes_match_any",
            Self::BytesSplit => "bytes_split",
            Self::BytesSplitlines => "bytes_splitlines",
            Self::BytesPartition => "bytes_partition",
            Self::BytesJoin => "bytes_join",
            Self::BytesStrip => "bytes_strip",
            Self::BytesRemoveAffix => "bytes_remove_affix",
            Self::BytesReplace => "bytes_replace",
            Self::BytesPad => "bytes_pad",
            Self::BytesZfill => "bytes_zfill",
            Self::BytesExpandtabs => "bytes_expandtabs",
            Self::BytesIsascii => "bytes_isascii",
            Self::BytesCase => "bytes_case",
            Self::BytesTest => "bytes_test",
            Self::BytesHex => "bytes_hex",
            Self::SetNew => "set_new",
            Self::SetAdd => "set_add",
            Self::SetContains => "set_contains",
            Self::SetDiscard => "set_discard",
            Self::SetRemove => "set_remove",
            Self::SetPop => "set_pop",
            Self::SetClear => "set_clear",
            Self::SetLength => "set_length",
            Self::SetNext => "set_next",
            Self::SetItem => "set_item",
            Self::SetRepr => "set_repr",
            Self::SetCopy => "set_copy",
            Self::SetCompare => "set_compare",
            Self::SetExtend => "set_extend",
            Self::SetIntersect => "set_intersect",
            Self::SetSubtract => "set_subtract",
            Self::SetRemoveAll => "set_remove_all",
            Self::SetSymmetric => "set_symmetric",
            Self::SetToggle => "set_toggle",
            Self::SetReplace => "set_replace",
            Self::SetRelation => "set_relation",
            Self::DictNew => "dict_new",
            Self::DictDerive => "dict_derive",
            Self::DictSet => "dict_set",
            Self::DictFind => "dict_find",
            Self::DictContains => "dict_contains",
            Self::DictGet => "dict_get",
            Self::DictGetOr => "dict_get_or",
            Self::DictKey => "dict_key",
            Self::DictValue => "dict_value",
            Self::DictPop => "dict_pop",
            Self::DictPopOr => "dict_pop_or",
            Self::DictPopitem => "dict_popitem",
            Self::DictSetdefault => "dict_setdefault",
            Self::DictLength => "dict_length",
            Self::DictClear => "dict_clear",
            Self::DictNext => "dict_next",
            Self::DictLastEntry => "dict_last_entry",
            Self::DictPrevious => "dict_previous",
            Self::DictCopy => "dict_copy",
            Self::DictUpdate => "dict_update",
            Self::DictEqual => "dict_equal",
            Self::DictRepr => "dict_repr",
            Self::DictView => "dict_view",
            Self::DictViewDict => "dict_view_dict",
            Self::DictViewContains => "dict_view_contains",
            Self::DictViewLength => "dict_view_length",
            Self::DictViewText => "dict_view_text",
            Self::DictViewCombine => "dict_view_combine",
            Self::DictViewCompare => "dict_view_compare",
            Self::RangeLast => "range_last",
            Self::InstanceText => "instance_text",
            Self::TypeText => "type_text",
            Self::TypeName => "type_name",
            Self::TypeAliasName => "type_alias_name",
            Self::TypeAliasModule => "type_alias_module",
            Self::TypeAliasNew => "type_alias_new",
            Self::ValueArity => "value_arity",
            Self::PrintCheck => "print_check",
            Self::PrintText => "print_text",
            Self::PrintFile => "print_file",
            Self::PrintFlush => "print_flush",
            Self::MethodNew => "method_new",
            Self::BuiltinMethodNew => "builtin_method_new",
            Self::MethodOrFunction => "method_or_function",
            Self::BoxInt => "box_int",
            Self::BoxFloat => "box_float",
            Self::BoxBool => "box_bool",
            Self::BoxNone => "box_none",
            Self::UnboxInt => "unbox_int",
            Self::UnboxFloat => "unbox_float",
            Self::UnboxBool => "unbox_bool",
            Self::FreeVariableUnbound => "free_variable_unbound",
            Self::ExceptionNew => "exception_new",
            Self::ExceptionPartText => "exception_part_text",
            Self::ExceptionArgsLength => "exception_args_length",
            Self::ExceptionPartTruth => "exception_part_truth",
            Self::ExceptionPartEqual => "exception_part_equal",
            Self::ExceptionArgumentsMatch => "exception_arguments_match",
            Self::ExceptionArgumentsAddress => "exception_arguments_address",
            Self::ExceptionFromList => "exception_from_list",
            Self::ExceptionKeywords => "exception_keywords",
            Self::ExceptionArgumentsAll => "exception_arguments_all",
            Self::ExceptionArgumentsTuple => "exception_arguments_tuple",
            Self::OsErrorNew => "os_error_new",
            Self::PercentDynamic => "percent_dynamic",
            Self::ExceptionSetCause => "exception_set_cause",
            Self::ExceptionThrow => "exception_throw",
            Self::ExceptionHandled => "exception_handled",
            Self::ExceptionClass => "exception_class",
            Self::ExceptionText => "exception_text",
            Self::ExceptionMatches => "exception_matches",
            Self::ExceptionEnter => "exception_enter",
            Self::ExceptionLeave => "exception_leave",
            Self::ExceptionKeep => "exception_keep",
            Self::ExceptionSetArguments => "exception_set_arguments",
            Self::IteratorNew => "iterator_new",
            Self::IteratorReversed => "iterator_reversed",
            Self::IterableIterator => "iterable_iterator",
            Self::ZipMany => "zip_many",
            Self::IteratorStepper => "iterator_stepper",
            Self::Iter => "iter",
            Self::IteratorAdvance => "iterator_advance",
            Self::GeneratorSend => "generator_send",
            Self::GeneratorThrow => "generator_throw",
            Self::GeneratorClose => "generator_close",
            Self::GeneratorSetResult => "generator_set_result",
            Self::GeneratorHasResult => "generator_has_result",
            Self::GeneratorResult => "generator_result",
            Self::GeneratorDelegate => "generator_delegate",
            Self::Unpack => "unpack",
            Self::CallName => "call_name",
            Self::CallMerge => "call_merge",
            Self::CallCheck => "call_check",
            Self::IteratorItem => "iterator_item",
            Self::ObjectType => "object_type",
            Self::ObjectRepr => "object_repr",
            Self::ObjectStr => "object_str",
            Self::ObjectIsTrue => "object_is_true",
            Self::IsInstance => "is_instance",
            Self::IntLength => "int_length",
            Self::Traceback => "traceback",
            Self::ListDelete => "list_delete",
            Self::ListDeleteSlice => "list_delete_slice",
            Self::ListAssignSlice => "list_assign_slice",
            Self::RangeNew => "range_new",
            Self::RangeLength => "range_length",
            Self::RangeBound => "range_bound",
            Self::RangeIndex => "range_index",
            Self::RangeCount => "range_count",
            Self::RangeGet => "range_get",
            Self::RangeSlice => "range_slice",
            Self::RangeContains => "range_contains",
            Self::RangeContainsFloat => "range_contains_float",
            Self::RangeEqual => "range_equal",
            Self::FormatInt => "format_int",
            Self::FormatBool => "format_bool",
            Self::FormatFloat => "format_float",
            Self::FormatStr => "format_str",
            Self::FormatOther => "format_other",
            Self::FormatObject => "format_object",
            Self::PercentInt => "percent_int",
            Self::PercentFloat => "percent_float",
            Self::PercentStr => "percent_str",
            Self::PercentChar => "percent_char",
            Self::PercentCharStr => "percent_char_str",
            Self::SysArgv => "sys_argv",
            Self::SysStdout => "sys_stdout",
            Self::SysStdin => "sys_stdin",
            Self::SysVersionInfo => "sys_version_info",
            Self::NotImplemented => "not_implemented",
            Self::OperandsUnsupported => "operands_unsupported",
            Self::CastFailed => "cast_failed",
            Self::AnyFailed => "any_failed",
            Self::AnyAttributeError => "any_attribute_error",
            Self::AnyStoreError => "any_store_error",
            Self::AnyUnaryError => "any_unary_error",
            Self::AnyGetItem => "any_get_item",
            Self::AnySetItem => "any_set_item",
            Self::AnyLength => "any_length",
            Self::AnyContains => "any_contains",
            Self::AnyIterator => "any_iterator",
            Self::AnyMethodFound => "any_method_found",
            Self::AnyMethod => "any_method",
            Self::AnyOrder => "any_order",
            Self::AnyBuiltinError => "any_builtin_error",
            Self::AnySliceBound => "any_slice_bound",
            Self::AnyBinary => "any_binary",
            Self::AnySlice => "any_slice",
            Self::AnySum => "any_sum",
            Self::AnyDict => "any_dict",
            Self::AnyReversed => "any_reversed",
            Self::AnySortKeyed => "any_sort_keyed",
            Self::AnyToContainer => "any_to_container",
            Self::ContainerIs => "container_is",
            Self::AnyAsIterator => "any_as_iterator",
            Self::AnyCall => "any_call",
            Self::AnyBind => "any_bind",
            Self::AnyDeleteItem => "any_delete_item",
            Self::AnyMerge => "any_merge",
            Self::AnyIsInstance => "any_isinstance",
            Self::AnyIsSubclass => "any_issubclass",
            Self::GuardFailed => "guard_failed",
            Self::OrderingUnsupported => "ordering_unsupported",
            Self::SlotRaised => "slot_raised",
            Self::SliceNew => "slice_new",
            Self::SliceBound => "slice_bound",
            Self::SliceIndex => "slice_index",
            Self::SliceEqual => "slice_equal",
            Self::ObjectHasTypeId => "object_has_type_id",
            Self::ObjectsEqual => "objects_equal",
            Self::SameFunction => "same_function",
            Self::TypeDerivesFrom => "type_derives_from",
            Self::TypeDerivesFromAny => "type_derives_from_any",
            Self::CtypesFloatArgument => "ctypes_float_argument",
            Self::SysGetRecursionLimit => "sys_getrecursionlimit",
            Self::SysSetRecursionLimit => "sys_setrecursionlimit",
            Self::SysStderr => "sys_stderr",
            Self::TextWrite => "text_write",
            Self::TextFlush => "text_flush",
            Self::Open => "open",
            Self::TextClose => "text_close",
            Self::TextEnter => "text_enter",
            Self::TextRead => "text_read",
            Self::TextReadline => "text_readline",
            Self::TextReadlines => "text_readlines",
            Self::TextWritelines => "text_writelines",
            Self::TextName => "text_name",
            Self::TextMode => "text_mode",
            Self::TextFileno => "text_fileno",
            Self::TextState => "text_state",
            Self::TextSeek => "text_seek",
            Self::TextTell => "text_tell",
            Self::TextTruncate => "text_truncate",
            Self::BinaryRead => "binary_read",
            Self::BinaryReadline => "binary_readline",
            Self::BinaryReadlines => "binary_readlines",
            Self::BinaryWrite => "binary_write",
            Self::OpenDescriptor => "open_descriptor",
            Self::TextDescriptorName => "text_descriptor_name",
            Self::ListAppendMoved => "list_append_moved",
            Self::ListSetMoved => "list_set_moved",
            Self::ListInsertMoved => "list_insert_moved",
            Self::SetAddMoved => "set_add_moved",
            Self::DictSetMoved => "dict_set_moved",
            Self::Input => "input",
            Self::MathAcos => "math_acos",
            Self::MathAcosh => "math_acosh",
            Self::MathAsin => "math_asin",
            Self::MathAsinh => "math_asinh",
            Self::MathAtan => "math_atan",
            Self::MathAtanh => "math_atanh",
            Self::MathCbrt => "math_cbrt",
            Self::MathCos => "math_cos",
            Self::MathCosh => "math_cosh",
            Self::MathErf => "math_erf",
            Self::MathErfc => "math_erfc",
            Self::MathExp => "math_exp",
            Self::MathExp2 => "math_exp2",
            Self::MathExpm1 => "math_expm1",
            Self::MathLog1p => "math_log1p",
            Self::MathSin => "math_sin",
            Self::MathSinh => "math_sinh",
            Self::MathSqrt => "math_sqrt",
            Self::MathTan => "math_tan",
            Self::MathTanh => "math_tanh",
            Self::MathLogFloat => "math_log_float",
            Self::MathLog2Float => "math_log2_float",
            Self::MathLog10Float => "math_log10_float",
            Self::MathFabs => "math_fabs",
            Self::MathDegrees => "math_degrees",
            Self::MathRadians => "math_radians",
            Self::MathFloor => "math_floor",
            Self::MathCeil => "math_ceil",
            Self::MathFrexpMantissa => "math_frexp_mantissa",
            Self::MathModfFraction => "math_modf_fraction",
            Self::MathModfIntegral => "math_modf_integral",
            Self::MathUlp => "math_ulp",
            Self::MathFrexpExponent => "math_frexp_exponent",
            Self::MathIsfinite => "math_isfinite",
            Self::MathIsinf => "math_isinf",
            Self::MathIsnan => "math_isnan",
            Self::MathIsnormal => "math_isnormal",
            Self::MathIssubnormal => "math_issubnormal",
            Self::MathSignbit => "math_signbit",
            Self::MathAtan2 => "math_atan2",
            Self::MathCopysign => "math_copysign",
            Self::MathFmod => "math_fmod",
            Self::MathRemainder => "math_remainder",
            Self::MathPow => "math_pow",
            Self::MathLogDivide => "math_log_divide",
            Self::MathFmax => "math_fmax",
            Self::MathFmin => "math_fmin",
            Self::MathFma => "math_fma",
            Self::MathLdexp => "math_ldexp",
            Self::MathNextafter => "math_nextafter",
            Self::MathIsclose => "math_isclose",
            Self::MathHypot => "math_hypot",
            Self::MathLogInt => "math_log_int",
            Self::MathLog2Int => "math_log2_int",
            Self::MathLog10Int => "math_log10_int",
            Self::MathFactorial => "math_factorial",
            Self::MathIsqrt => "math_isqrt",
            Self::MathPermAll => "math_perm_all",
            Self::MathComb => "math_comb",
            Self::MathPerm => "math_perm",
            Self::MathGcd => "math_gcd",
            Self::MathGcdList => "math_gcd_list",
            Self::MathLcmList => "math_lcm_list",
            Self::MathGamma => "math_gamma",
            Self::MathLgamma => "math_lgamma",
            Self::MathFsum => "math_fsum",
            Self::MathDist => "math_dist",
            Self::MathProdInt => "math_prod_int",
            Self::MathProdFloat => "math_prod_float",
            Self::MathProdMixed => "math_prod_mixed",
            Self::MathHasFloat => "math_has_float",
            Self::HashValue => "hash_value",
            Self::MathSumprodInt => "math_sumprod_int",
            Self::MathSumprodFloat => "math_sumprod_float",
            Self::MathLcm => "math_lcm",
            Self::Ascii => "ascii",
            Self::CdataNew => "cdata_new",
            Self::CdataGetInt => "cdata_get_int",
            Self::CdataSetInt => "cdata_set_int",
            Self::CdataGetFloat => "cdata_get_float",
            Self::CdataSetFloat => "cdata_set_float",
            Self::CdataGetBool => "cdata_get_bool",
            Self::CdataSetBool => "cdata_set_bool",
            Self::CdataGetBytes => "cdata_get_bytes",
            Self::CdataSetBytes => "cdata_set_bytes",
            Self::CdataGetAddress => "cdata_get_address",
            Self::CdataSetAddress => "cdata_set_address",
            Self::CdataPointer => "cdata_pointer",
            Self::CdataContents => "cdata_contents",
            Self::CdataItem => "cdata_item",
            Self::CdataLength => "cdata_length",
            Self::CdataSize => "cdata_size",
            Self::CdataField => "cdata_field",
            Self::CdataGetChar => "cdata_get_char",
            Self::CdataSetCharBytes => "cdata_set_char_bytes",
            Self::CdataSetCharInt => "cdata_set_char_int",
            Self::CdataGetWideChar => "cdata_get_wide_char",
            Self::CdataSetWideChar => "cdata_set_wide_char",
            Self::CdataGetWideText => "cdata_get_wide_text",
            Self::CdataSetWideText => "cdata_set_wide_text",
            Self::CdataCharsValue => "cdata_chars_value",
            Self::CdataCharsRaw => "cdata_chars_raw",
            Self::CdataSetCharsValue => "cdata_set_chars_value",
            Self::CdataSetCharsRaw => "cdata_set_chars_raw",
            Self::CdataWideCharsValue => "cdata_wide_chars_value",
            Self::CdataSetWideCharsValue => "cdata_set_wide_chars_value",
            Self::CtypesWideText => "ctypes_wide_text",
            Self::CtypesCharArgument => "ctypes_char_argument",
            Self::CtypesCharIntArgument => "ctypes_char_int_argument",
            Self::CtypesWideCharArgument => "ctypes_wide_char_argument",
            Self::CdataArrayClass => "cdata_array_class",
            Self::CdataPointerClass => "cdata_pointer_class",
            Self::CdataClassSize => "cdata_class_size",
            Self::CdataNewOf => "cdata_new_of",
            Self::CdataPointerTo => "cdata_pointer_to",
            Self::CdataSetContents => "cdata_set_contents",
            Self::CdataCopyChecked => "cdata_copy_checked",
            Self::CdataSetPointerChecked => "cdata_set_pointer_checked",
            Self::CdataSlice => "cdata_slice",
            Self::CdataSliceBytes => "cdata_slice_bytes",
            Self::CdataSliceStr => "cdata_slice_str",
            Self::CtypesByref => "ctypes_byref",
            Self::CtypesCast => "ctypes_cast",
            Self::CtypesCastBytes => "ctypes_cast_bytes",
            Self::CtypesCastAddress => "ctypes_cast_address",
            Self::CtypesAddressOf => "ctypes_address_of",
            Self::CtypesStringBuffer => "ctypes_string_buffer",
            Self::CtypesStringBufferSized => "ctypes_string_buffer_sized",
            Self::CdataSetCharsField => "cdata_set_chars_field",
            Self::CdataSetWideCharsField => "cdata_set_wide_chars_field",
            Self::CdataGetBits => "cdata_get_bits",
            Self::CdataSetBits => "cdata_set_bits",
            Self::CtypesLibraryName => "ctypes_library_name",
            Self::CtypesCallback => "ctypes_callback",
            Self::CtypesFunctionAddress => "ctypes_function_address",
        }
    }
}

#[cfg(test)]
mod tests;
