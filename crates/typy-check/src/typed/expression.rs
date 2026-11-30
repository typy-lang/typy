//! Expressions after checking, each with its type.

use typy_diagnostics::Span;
use typy_source::syntax::{BinaryOperator, BoolOperator, CompareOperator, UnaryOperator};

use super::constant::TypedConstant;
use super::function::FunctionId;
use super::symbol::SymbolId;
use crate::builtin::Builtin;
use crate::types::Type;

/// An expression after checking, with its type.
#[derive(Clone, Debug, PartialEq)]
pub struct TypedExpr {
    /// What the expression does.
    pub kind: TypedExprKind,
    /// Its type.
    pub ty: Type,
    /// Where it is.
    pub span: Span,
}

/// One argument of a call, in source order, with the parameter it binds.
#[derive(Clone, Debug, PartialEq)]
pub struct Argument {
    /// The index of the parameter in the callee's signature.
    pub parameter: usize,
    /// How the value reaches the parameter.
    pub passed: Passed,
    /// The value.
    pub value: TypedExpr,
}

/// How an argument reaches its parameter (EXP-17, ADR-0073).
#[derive(Clone, Debug, PartialEq)]
pub enum Passed {
    /// By its position, also into `*args`.
    Position,
    /// By the parameter's name.
    Name,
    /// By a keyword `**kwargs` takes, this one.
    Keyword(String),
    /// `*tuple` of a tuple of a fixed number of items: each item by its position, to the
    /// parameter at the same place in this list.
    Items(Vec<usize>),
    /// A list of every positional value from the first `*iterable` of unknown length on,
    /// bound from `parameter` on when the call runs.
    Tail,
    /// `**dict`: each entry by its key, bound when the call runs.
    Entries,
    /// The value of a default a call makes, used when no argument fills the parameter.
    Default,
}

/// What an expression does.
#[derive(Clone, Debug, PartialEq)]
#[allow(
    missing_docs,
    reason = "each variant is the Python expression of the same name"
)]
pub enum TypedExprKind {
    Constant(TypedConstant),
    Local(SymbolId),
    /// A module variable, read as it is now; outside the module's own code it may be unbound
    /// and raise `NameError`, and a call may assign it (SMT-08, ADR-0015).
    ModuleVariable(SymbolId),
    /// `module.name`, a module variable of another module read through its module object;
    /// it raises `AttributeError` while unbound (MOD-10).
    ModuleAttribute {
        module: String,
        symbol: SymbolId,
    },
    /// `package.module`, the module object of a submodule, which raises `AttributeError`
    /// until the submodule is initialised.
    Submodule(String),
    /// The type alias object at this index of `TypedProgram::type_aliases` (SMT-12).
    TypeAliasObject(u32),
    /// The typing value at this index of `TypedProgram::typing_values` (TYP-18).
    TypingValue(u32),
    /// A new copy of the alias at this index of `TypedProgram::type_aliases`, which a
    /// function's `type` statement makes each time it runs (TYP-18).
    NewTypeAlias(u32),
    /// A read of `sys.version_info` held as a value: `value` is evaluated, then `result`,
    /// a constant: the tuple of its items, which a tuple's operations read, or a comparison
    /// of them already made (LIB-16).
    VersionRead {
        /// The `sys.version_info` value.
        value: Box<TypedExpr>,
        /// What the read gives.
        result: Box<TypedExpr>,
    },
    /// `alias.__name__`, or `alias.__module__` when `module` is set, of a type alias (SMT-12).
    TypeAliasPart {
        /// The type alias.
        alias: Box<TypedExpr>,
        /// Whether the part is `__module__`.
        module: bool,
    },
    /// `value`, a call or a class read through a lazy import, which first runs the import
    /// when its statement ran and its names were not used yet (MOD-06).
    Lazy {
        reify: FunctionId,
        value: Box<TypedExpr>,
    },
    /// A built-in iterable or an iterator held as an `Iterable[T]`: the same object (TYP-15).
    AsIterable(Box<TypedExpr>),
    /// An instance of an iterator class held as an `Iterator[T]`: the same object (TYP-20).
    AsIterator(Box<TypedExpr>),
    /// `__name__`, which is `"__main__"` in the main module (STD-06).
    ModuleName,
    Binary {
        left: Box<TypedExpr>,
        operator: BinaryOperator,
        right: Box<TypedExpr>,
    },
    Unary {
        operator: UnaryOperator,
        operand: Box<TypedExpr>,
    },
    BoolOp {
        operator: BoolOperator,
        values: Vec<TypedExpr>,
    },
    Compare {
        left: Box<TypedExpr>,
        operators: Box<[CompareOperator]>,
        comparators: Vec<TypedExpr>,
        /// What the comparison shows of a variable it compares with constants (TYP-28).
        narrowing: Option<Box<LiteralTest>>,
    },
    IfExp {
        test: Box<TypedExpr>,
        body: Box<TypedExpr>,
        orelse: Box<TypedExpr>,
    },
    /// A call of a program function. Arguments are in source order, which is evaluation order (EXP-01); missing ones take their defaults.
    Call {
        function: FunctionId,
        arguments: Vec<Argument>,
        /// True for a method called on an instance, which runs the method of the instance's
        /// class when that class defines it again; false for a function and for `super()`
        /// (ADR-0021).
        dispatch: bool,
    },
    /// A function of the program read as a value: its function object, of a `Callable`
    /// type (FUN-05, ADR-0060).
    FunctionValue(FunctionId),
    /// The capture at this position of the nested function that is running: a copy of a
    /// variable of a function around it, made when its `def` ran (FUN-04, ADR-0061).
    Capture(u32),
    /// The function object of the nested function that is running, which its own name reads
    /// inside it (FUN-04).
    RunningFunction,
    /// The value of a variable of this function that lives in a cell, which a nested function
    /// shares (FUN-04, ADR-0061).
    CellRead(SymbolId),
    /// The cell of a variable of this function, which a nested `def` captures.
    CellObject(SymbolId),
    /// The value of the captured cell at this position of the running nested function; reading
    /// one no value was assigned to yet raises `NameError`, as CPython does.
    CapturedCell(u32),
    /// The captured cell at this position, which a `def` nested in the running function
    /// captures in turn.
    CapturedCellObject(u32),
    /// A `lambda`: a new function object of `function`, which holds the value of each of
    /// `captures`, in order (EXP-14, ADR-0060).
    Lambda {
        function: FunctionId,
        captures: Vec<TypedExpr>,
    },
    /// The capture at `index` of `closure`, the function object of the nested function
    /// `function`: what a later function of a group copies from the first, so every function
    /// of the group holds the same captures (FUN-04, ADR-0061).
    CaptureOf {
        function: FunctionId,
        closure: Box<TypedExpr>,
        index: u32,
    },
    /// A call by name of a nested function: its code, given `closure`, its function object,
    /// first, then the arguments, as a call of a function by name binds them (FUN-04).
    CallNested {
        function: FunctionId,
        closure: Box<TypedExpr>,
        arguments: Vec<Argument>,
    },
    /// A method read through an instance: a new bound method of `object` and the method of
    /// its class (FUN-05, ADR-0060). `methods` holds the method of the instance's static class
    /// first, then each override among its subclasses, after the classes it derives from; the
    /// last whose class the object is an instance of is bound. With `binds_class`, the
    /// methods are copies of a class method, and the object's class is bound in place of the
    /// object, as CPython binds `cls` (FUN-09, ADR-0079).
    BoundMethod {
        object: Box<TypedExpr>,
        methods: Vec<(super::class::ClassId, FunctionId)>,
        binds_class: bool,
    },
    /// A static method read through an instance whose subclasses define it again: `object` is
    /// evaluated, and the value is the function of its class among `functions`, chosen as
    /// `BoundMethod` chooses, binding nothing, or for a class in `binds`, which defines it
    /// again as a method, a bound method of that method and the object (FUN-09, ADR-0079).
    ChosenFunction {
        object: Box<TypedExpr>,
        functions: Vec<(super::class::ClassId, FunctionId)>,
        binds: Box<[super::class::ClassId]>,
    },
    /// A method read through a protocol value as a value: `object` is evaluated, and the value
    /// is a bound method of it and the method its class has among those
    /// `TypedProgram::protocol_methods` gives for the protocol and the name (FUN-09).
    ProtocolMethod {
        object: Box<TypedExpr>,
        protocol: super::class::ClassId,
        name: String,
    },
    /// A call through a function value with `*` (EXP-22): `callee` is evaluated, then the
    /// values before the first `*`, then the list `rest` of every value from it on, whose
    /// length is checked against the `Callable`'s parameters left when the program runs.
    CallValueUnpacked {
        callee: Box<TypedExpr>,
        fixed: Vec<TypedExpr>,
        rest: Box<TypedExpr>,
    },
    /// A call through a function value: `callee` is evaluated, then the arguments, one for
    /// each parameter of its `Callable` type, in order (FUN-05).
    CallValue {
        callee: Box<TypedExpr>,
        arguments: Vec<TypedExpr>,
    },
    /// A new instance of a class, made by calling the class: the instance is made, then
    /// `__init__` runs on it with the arguments (CLS-01).
    New {
        class: super::class::ClassId,
        init: Option<FunctionId>,
        arguments: Vec<Argument>,
    },
    /// A new exception of a class, made by calling the class with positional arguments of
    /// any type, which the exception keeps (ADR-0013).
    NewException {
        class: crate::exception::ExceptionClass,
        arguments: Vec<TypedExpr>,
        /// The `__init__` of a class of the program, which takes the arguments in place of
        /// `arguments`.
        init: Option<Box<InitCall>>,
    },
    /// A new exception of a class without an `__init__` of the program's, called with `*` or
    /// `**` (EXP-22, ADR-0083).
    NewExceptionUnpacked(Box<UnpackedException>),
    /// `math.gcd`, `math.lcm` or `math.hypot` of the items of a list, which `*` gave a call
    /// (EXP-22).
    MathOfList {
        function: crate::math::MathFunction,
        values: Box<TypedExpr>,
    },
    /// `zip(*iterables)` of the iterables a list holds, an iterator of `tuple[T, ...]` items,
    /// whose iterables of different lengths raise `ValueError` when `strict` is true (EXP-22).
    ZipMany {
        iterables: Box<TypedExpr>,
        strict: Option<Box<TypedExpr>>,
    },
    /// `super().__init__(arguments)` in the `__init__` of an exception class whose bases have
    /// no `__init__` of the program's: the exception's arguments become these (CLS-14).
    SetArguments {
        exception: Box<TypedExpr>,
        arguments: Vec<TypedExpr>,
    },
    /// `iter(source)` of a built-in iterable: a new iterator over it (CST-09).
    Iter(Box<TypedExpr>),
    /// `reversed(source)` of a value held as an `Iterable[T]` that is one of several built-in
    /// sequences, or a dict or a view of one: a new iterator that reads it from its last item
    /// (LIB-20).
    Reversed(Box<TypedExpr>),
    /// `next(iterator)` or `next(iterator, default)`: the next item of an iterator, or of an
    /// instance whose class's `__next__` is `method`; at the end, the default, or
    /// `StopIteration` without one (CST-08, CST-09).
    Next {
        iterator: Box<TypedExpr>,
        method: Option<super::function::FunctionId>,
        default: Option<Box<TypedExpr>>,
    },
    /// An attribute of an instance, by its position in the class's attributes (CLS-01).
    Attribute {
        object: Box<TypedExpr>,
        index: usize,
    },
    /// `type(value)`: the value is evaluated, and its type object is the result (CLS-12).
    TypeOf(Box<TypedExpr>),
    /// The type object a class name or a built-in type name gives as a value.
    TypeObject(Box<crate::types::TypeObjectOf>),
    /// `typing.cast(T, value)` of a value the checker cannot prove is a `T`: the value is
    /// tested as `isinstance` tests it and given as a `T`, or `TypeError` is raised (TYP-24,
    /// ADR-0091).
    Cast(Box<CastCheck>),
    /// `__name__` of a type object.
    TypeName(Box<TypedExpr>),
    /// An f-string: its literal text and formatted fields, joined in order (LEX-07).
    FString(Vec<FStringPart>),
    /// A value of `sys`: `argv`, `stdout` or `stderr` (LIB-04).
    SysValue(crate::sys::SysValue),
    /// The C library a `ctypes.CDLL` or `ctypes.cdll.LoadLibrary` call declares, by its index
    /// in `TypedProgram::foreign_libraries`: the build links it, and its value is one immortal
    /// object (FFI-01, FFI-09).
    ForeignLibrary(u32),
    /// A call of a C function, by its index in `TypedProgram::foreign_functions`, with its
    /// arguments in order (FFI-02, FFI-03).
    ForeignCall {
        function: u32,
        arguments: Vec<TypedExpr>,
    },
    /// What a program does with a `ctypes` object or class (FFI-03, ADR-0048).
    CData(super::cdata::CDataExpr),
    /// `sys.exit(code)`, which raises `SystemExit` with `code` (LIB-04).
    SysExit(Option<Box<TypedExpr>>),
    /// `sys.getrecursionlimit()`, without a value, or `sys.setrecursionlimit(limit)`
    /// (LIB-13).
    RecursionLimit(Option<Box<TypedExpr>>),
    /// `format % values` with a format the runtime reads, which is known only when the
    /// program runs or takes the items of a `tuple[T, ...]` (LIB-11).
    PercentDynamic {
        format: Box<TypedExpr>,
        values: Box<TypedExpr>,
    },
    /// An operation on `args` of an exception or `code` of a `SystemExit`, read from the
    /// exception (EXC-11, EXC-13, ADR-0030).
    ExceptionPart {
        exception: Box<TypedExpr>,
        part: ExceptionPart,
        operation: PartOperation,
    },
    /// `args` of an exception as a value of its own, read from the exception's arguments by
    /// their layout; `code` of a `SystemExit` is read through it (EXC-15, ADR-0034). When
    /// `raw`, the arguments as the exception holds them, file names included, which the
    /// attributes of an `OSError` read (ADR-0035).
    ExceptionArguments {
        exception: Box<TypedExpr>,
        raw: bool,
    },
    /// `name`, `mode` or `closed` of a text file (LIB-14).
    FileAttribute {
        file: Box<TypedExpr>,
        attribute: FileAttribute,
    },
    /// `input(prompt)`: a line of standard input (LIB-04).
    Input(Option<Box<TypedExpr>>),
    /// A `bytes` of the one byte an `int` is, which a search of `bytes` or a bytearray takes
    /// for the `int`, raising `ValueError` for one outside 0 to 255 (LIB-39).
    ByteOf(Box<TypedExpr>),
    /// `open(path, mode)` in a text mode: `mode` as written, which the file's `repr` shows,
    /// and how it opens the file (LIB-04, ADR-0019).
    Open {
        path: Box<TypedExpr>,
        mode: String,
        access: crate::open::OpenAccess,
        options: Box<OpenOptions>,
    },
    /// A call of a function of `math`, with its arguments in the order the function takes
    /// them; a keyword not given is `None` (LIB-05).
    MathCall {
        function: crate::math::MathFunction,
        arguments: Vec<TypedExpr>,
    },
    /// A call of a function of `_typy`, its arguments by position (LIB-30).
    SystemCall {
        function: crate::system::SystemFunction,
        arguments: Vec<TypedExpr>,
    },
    /// `format % values` with a literal format: the right operand, evaluated once, and the
    /// pieces that make the text (LIB-10).
    PercentFormat {
        values: Box<TypedExpr>,
        parts: Vec<super::percent::PercentPart>,
    },
    /// A call of `print` (LIB-01, LIB-04).
    Print(Box<PrintCall>),
    /// `sorted`, `sum`, `any`, `all`, or `min` or `max` of one iterable, with the one optional
    /// value the builtin takes: `reverse`, `start` or `default` (LIB-02).
    IterableBuiltin {
        builtin: Builtin,
        iterable: Box<TypedExpr>,
        option: Option<Box<TypedExpr>>,
    },
    /// `sorted`, `min` or `max` of a list with a `key`, or `list.sort` with one (FUN-05): the
    /// list, then the key and the option, `reverse` or `default`, in the order the call writes
    /// them, then the key of each item, once and in order; the items are ordered or compared by
    /// their keys alone, as CPython orders them.
    Keyed {
        operation: KeyedOperation,
        list: Box<TypedExpr>,
        key: Box<TypedExpr>,
        option: Option<Box<TypedExpr>>,
        /// Whether the call writes the option before the key.
        option_first: bool,
    },
    /// A `tuple[T, ...]` made from a fixed tuple whose items are all of type `T`, or from a new
    /// list that `tuple(source)` built (DAT-14).
    TupleOf(Box<TypedExpr>),
    /// `list(source)`: a new list of every value the source gives, in order (LIB-02).
    ListOf(Box<super::statement::LoopSource>),
    /// `value in instance` of a class without `__contains__`: the value is held in `held`,
    /// then the instance is iterated as `for` does, each item held in `each`, until `test`,
    /// which reads the two, holds (CLS-23).
    IterContains {
        /// The value looked for, evaluated first.
        value: Box<TypedExpr>,
        /// The hidden variable that holds it.
        held: SymbolId,
        /// The instance's items.
        source: Box<super::statement::LoopSource>,
        /// The hidden variable that holds each item.
        each: SymbolId,
        /// `each is held or each == held`, as CPython compares an item with the value.
        test: Box<TypedExpr>,
        /// Whether the result is negated, for `not in`.
        negated: bool,
    },
    /// `set(source)`: a new set of every value the source gives, added in order, or a copy of
    /// the source when it is a set (DAT-10).
    SetOf(Box<super::statement::LoopSource>),
    /// A set display, one value per item, in order (DAT-10).
    Set(Vec<TypedExpr>),
    /// A list, set or dict comprehension: `element`, or `element: value` for a dict, made for
    /// each value its clauses give, in its own scope (EXP-12).
    Comprehension {
        element: Box<TypedExpr>,
        value: Option<Box<TypedExpr>>,
        generators: Vec<super::statement::Generator>,
    },
    /// A value of `T`, or `None`, held as a `T | None` (TYP-06, ADR-0011).
    Wrap(Box<TypedExpr>),
    /// `target := value`: the value, stored in the variable and given (EXP-13).
    Named {
        target: SymbolId,
        value: Box<TypedExpr>,
    },
    /// An instance, or an optional one, held as an instance of a class it derives from: the
    /// same object, whose type is the expression's (CLS-04).
    Upcast(Box<TypedExpr>),
    /// The value of a `T | None` that a test showed is not `None` (TYP-13).
    Unwrap(Box<TypedExpr>),
    /// The value of an attribute path a test or an assignment narrowed to `T`, tested when it
    /// is read: a call may have set it to `None`, which raises `raised`, the exception CPython
    /// raises for the read's use (TYP-38, ADR-0124).
    NoneChecked {
        value: Box<TypedExpr>,
        raised: Box<TypedExpr>,
    },
    /// An instance, or an exception, held as an instance of a class derived from its static
    /// class, which an `isinstance` test showed it is: the same object (TYP-07).
    Downcast(Box<TypedExpr>),
    /// `isinstance(value, classes)` (CLS-09).
    IsInstance(Box<IsInstanceTest>),
    /// `issubclass(class, classes)`: the class, then each of `bases`, type objects evaluated
    /// in order, and true when the class is or derives from one of them (CLS-19, ADR-0084).
    IsSubclass {
        class: Box<TypedExpr>,
        bases: Vec<TypedExpr>,
    },
    /// An operation on a variable that holds a union, checked for each member (TYP-14).
    EachMember(Box<EachMember>),
    /// The `int` a class's `__len__` returned, checked to be a length, which raises
    /// `ValueError` when it is negative (CLS-07).
    CheckedLength(Box<TypedExpr>),
    /// A comparison of instances that calls a comparison method (CLS-07, ADR-0026).
    OperatorCall(Box<OperatorCall>),
    /// A dict display: each key and its value, in order (DAT-09).
    Dict {
        keys: Vec<TypedExpr>,
        values: Vec<TypedExpr>,
    },
    /// `dict(source)`: a copy of a dict, or a dict of the `(key, value)` pairs the source gives,
    /// set in order (DAT-09).
    DictOf(Box<super::statement::LoopSource>),
    /// `dict(name=value, ...)` or `dict(source, name=value, ...)`: the source's pairs, then
    /// each name as a `str` key with its value, in order (DAT-16).
    DictWith {
        source: Option<Box<super::statement::LoopSource>>,
        entries: Vec<(String, TypedExpr)>,
    },
    /// `dict.fromkeys(source, value)`: each item of the source as a key, mapped to the one
    /// value, or to `None` when none is given (DAT-16).
    DictFromKeys {
        source: Box<super::statement::LoopSource>,
        value: Option<Box<TypedExpr>>,
    },
    /// `dict[key]`, which raises `KeyError` for a missing key (DAT-09).
    DictItem {
        dict: Box<TypedExpr>,
        key: Box<TypedExpr>,
    },
    /// A call of any other builtin of 0.1, with positional arguments only.
    Builtin {
        builtin: Builtin,
        arguments: Vec<TypedExpr>,
    },
    /// `value[index]` on a `str`.
    Index {
        value: Box<TypedExpr>,
        index: Box<TypedExpr>,
    },
    /// A tuple display, one value per item (DAT-08).
    Tuple(Vec<TypedExpr>),
    /// A list display, one value per item, in order (DAT-07).
    List(Vec<TypedExpr>),
    /// `list[index]`, counted from the end when negative (DAT-11).
    ListItem {
        list: Box<TypedExpr>,
        index: Box<TypedExpr>,
    },
    /// `value[lower:upper:step]` on a `str` or a list, each bound optional (DAT-12).
    Slice {
        value: Box<TypedExpr>,
        lower: Option<Box<TypedExpr>>,
        upper: Option<Box<TypedExpr>>,
        step: Option<Box<TypedExpr>>,
    },
    /// A method of a built-in type called on `receiver` (LIB-03).
    Method {
        receiver: Box<TypedExpr>,
        method: crate::method::Method,
        arguments: Vec<Argument>,
    },
    /// A new tuple of the items of `tuple` at positions known when compiling (DAT-12).
    TupleSlice {
        tuple: Box<TypedExpr>,
        positions: Vec<usize>,
    },
    /// The item of a tuple at a position known when compiling, counted from the start.
    TupleItem {
        tuple: Box<TypedExpr>,
        index: usize,
    },
    /// `NotImplemented`, the runtime's one object of its type (CLS-21).
    NotImplemented,
    /// `start`, `stop` or `step` of a slice, by its position 0, 1 or 2: an `int` or `None`
    /// (CLS-23); or of a range, an `int` (LIB-40).
    SliceBound {
        /// The slice or the range.
        slice: Box<TypedExpr>,
        /// The position of the bound.
        part: u8,
    },
    /// A class variable some subclass holds one of its own of: the first of these module
    /// variables that is bound, from the class read through up to the class whose body gives
    /// it (CLS-25, ADR-0037).
    ClassVariable(Vec<SymbolId>),
    /// An iterator over an `Any` value, which gives each item as an object, boxed as the
    /// value's iterator holds it (TYP-25, ADR-0126).
    AnyIterator(Box<TypedExpr>),
    /// An `Any` value converted to a container of declared item types, the expression's type:
    /// the same object when it holds its items as declared, else a new container of them
    /// (TYP-25, ADR-0127). `shape` describes the type to the runtime, and `classes` is a list
    /// of the type objects it names, in order.
    AnyToContainer {
        value: Box<TypedExpr>,
        shape: String,
        classes: Box<TypedExpr>,
    },
    /// The arguments of a call of an `Any` value bound to the parameters of `function`, as
    /// CPython binds them: a list of one object for each parameter, which the boxed entry of
    /// `function` converts to the parameters' types (ADR-0128). `defaults` is a list of the
    /// values of the parameters that have one, in order.
    AnyBind {
        function: super::function::FunctionId,
        arguments: Box<TypedExpr>,
        keywords: Box<TypedExpr>,
        defaults: Box<TypedExpr>,
    },
    /// `operation` on a built-in collection an `Any` value holds, its operands each an object,
    /// which the runtime performs by the collection's item kind (TYP-25, ADR-0126).
    AnyCollection {
        operation: CollectionOperation,
        operands: Vec<TypedExpr>,
    },
    /// `target = value` as an expression that gives `None`: an arm of an assignment through
    /// an `Any` value, which the value's type picks (TYP-25, ADR-0125).
    Stored {
        target: Box<super::statement::AssignTarget>,
        value: Box<TypedExpr>,
    },
    /// The exception CPython raises for `operation` on `operands`, of which no type defines
    /// it, made from the operands' types when the program runs (TYP-25, ADR-0125).
    AnyFailure {
        operation: Box<AnyOperation>,
        operands: Vec<TypedExpr>,
    },
    /// `first`, evaluated for its effects and dropped, then `then`, which gives the value: a
    /// static method called through an instance that is not a variable (CLS-25).
    Sequence {
        first: Box<TypedExpr>,
        then: Box<TypedExpr>,
    },
    /// The hash of a value as a set or a dict hashes it, which the `__hash__` a dataclass gets
    /// returns for the tuple of its fields (CLS-16). No program names it; `hash` itself is
    /// not provided, since CPython draws the key of a `str` hash at random.
    Hash(Box<TypedExpr>),
    /// Raises the exception its operand makes, in place of a value of the expression's type,
    /// which no path receives: the item of a union's tuple member that is too short for the
    /// position (DAT-08, ADR-0034).
    Raise(Box<TypedExpr>),
    /// What a generator received at the `yield` its step resumed after: the value `send`
    /// gave, or `None` when `next`, a `for` loop or `send(None)` resumed it (SMT-11).
    Received,
    /// The item the iterator a `yield from` delegates to yielded last (SMT-11).
    DelegatedItem,
    /// A list, set or tuple display that unpacks iterables with `*`: the collection gets each
    /// part in order (EXP-17).
    Spread {
        kind: SpreadKind,
        parts: Vec<SpreadPart>,
    },
    /// A dict display that unpacks dicts with `**`: the dict gets each part in order (EXP-17).
    DictSpread(Vec<DictPart>),
    /// What the generator a `yield from` delegated to returned, or `None` (FUN-07).
    DelegatedResult,
}

/// The collection a display with `*` builds (EXP-17).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpreadKind {
    /// `[*a, b]`.
    List,
    /// `{*a, b}`.
    Set,
    /// `(*a, b)`, a `tuple[T, ...]`.
    Tuple,
}

/// One part of a display with `*`.
#[derive(Clone, Debug, PartialEq)]
pub enum SpreadPart {
    /// An item.
    Item(TypedExpr),
    /// `*source`: each value of the source, as a `for` loop reads it.
    Each(Box<super::statement::LoopSource>),
    /// `*source` whose values, of type `from`, are held as the items, of type `to`, are held
    /// otherwise: each is widened to `to` as it is added, as a `str` is to `str | Place`
    /// (EXP-17).
    Widened {
        /// The values `*` unpacks.
        source: Box<super::statement::LoopSource>,
        /// The type of each value.
        from: Type,
        /// The type of each item, which holds the value's.
        to: Type,
    },
}

/// One part of a dict display with `**`.
#[derive(Clone, Debug, PartialEq)]
pub enum DictPart {
    /// `key: value`.
    Entry(TypedExpr, TypedExpr),
    /// `**dict`: each entry of the dict.
    Merge(TypedExpr),
}

/// A call of an exception class with `*` or `**` (EXP-22, ADR-0083).
#[derive(Clone, Debug, PartialEq)]
pub struct UnpackedException {
    /// The class called.
    pub class: crate::exception::ExceptionClass,
    /// The positional values, which become the exception's arguments.
    pub values: ExceptionValues,
    /// The dicts `**` unpacks, which must hold no entry when the call runs, since an exception
    /// class takes no keywords.
    pub options: Vec<TypedExpr>,
}

/// The positional values of a call of an exception class with `*` or `**`.
#[derive(Clone, Debug, PartialEq)]
pub enum ExceptionValues {
    /// Each value, laid out as the arguments of a call without unpacking.
    Each(Vec<TypedExpr>),
    /// One list of every value, whose number only the run knows.
    Listed(TypedExpr),
}

impl UnpackedException {
    /// Returns the values the call evaluates, in order: the positional ones, then the dicts.
    #[must_use]
    pub fn expressions(&self) -> Vec<&TypedExpr> {
        let values: Vec<&TypedExpr> = match &self.values {
            ExceptionValues::Each(values) => values.iter().collect(),
            ExceptionValues::Listed(list) => vec![list],
        };
        values.into_iter().chain(&self.options).collect()
    }
}

/// `print(values, sep=sep, end=end, file=file, flush=flush)`; each keyword is present only
/// when written, and `file` only when it is not `None` (LIB-04).
#[derive(Clone, Debug, PartialEq)]
pub struct PrintCall {
    /// The values printed, in order.
    pub values: Vec<TypedExpr>,
    /// The positions of `values` that hold a list of the values of a `*iterable`, each
    /// written as a value of its own (EXP-17).
    pub each: Vec<usize>,
    /// What is written between two values.
    pub sep: Option<TypedExpr>,
    /// What is written after the last value.
    pub end: Option<TypedExpr>,
    /// The text file written to.
    pub file: Option<TypedExpr>,
    /// Whether standard output is written out after.
    pub flush: Option<TypedExpr>,
    /// The dicts `**` gives, of one value type, whose keys bind to the keywords when the
    /// call runs (EXP-22).
    pub options: Vec<TypedExpr>,
}

/// One piece of an f-string or of a format specification after checking.
#[derive(Clone, Debug, PartialEq)]
pub enum FStringPart {
    /// Literal text.
    Literal(String),
    /// A formatted value.
    Field(Box<FormattedValue>),
}

/// A conversion a replacement field applies before it formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conversion {
    /// `!s`: `str(value)`.
    Str,
    /// `!r`: `repr(value)`.
    Repr,
    /// `!a`: `ascii(value)`.
    Ascii,
}

/// A replacement field after checking: `format(conversion(value), spec)`.
#[derive(Clone, Debug, PartialEq)]
pub struct FormattedValue {
    /// The value.
    pub value: TypedExpr,
    /// The conversion, if any.
    pub conversion: Option<Conversion>,
    /// The format specification, if the field has one, itself text and fields.
    pub spec: Option<Vec<FStringPart>>,
}

/// A call of the `__init__` of an exception class on the new exception (CLS-03). The arguments
/// written by position, which come first, are also the exception's arguments, as CPython's
/// `BaseException.__new__` keeps them.
#[derive(Clone, Debug, PartialEq)]
pub struct InitCall {
    /// The `__init__`, the class's own or the nearest base's.
    pub function: super::function::FunctionId,
    /// Its arguments after the instance, in source order.
    pub arguments: Vec<Argument>,
    /// How many of them come first, written by position.
    pub positional: usize,
}

/// `left op right` that calls an operator or comparison method: `forward` of the left
/// operand's class, or `reflected` of the right operand's. With both, the reflected method runs
/// first when the right operand's class derives from the left's, as `kind` says; with one,
/// that one runs. A method that returns `NotImplemented` gives way to the next one, and the
/// last to what `kind` says (CLS-07, CLS-21, ADR-0026, ADR-0038).
#[derive(Clone, Debug, PartialEq)]
pub struct OperatorCall {
    /// The left operand, evaluated first.
    pub left: TypedExpr,
    /// The right operand.
    pub right: TypedExpr,
    /// The method of the left operand's class, which takes the right operand.
    pub forward: Option<FunctionId>,
    /// The reflected method of the right operand's class, which takes the left operand.
    pub reflected: Option<FunctionId>,
    /// The reflected method of the left operand's class, whose entry the runtime compares
    /// with the right operand's to decide which runs.
    pub left_reflected: Option<FunctionId>,
    /// Whether the result is negated: `!=` without `__ne__` is `not` of `__eq__`.
    pub negated: bool,
    /// The in-place method of an augmented assignment, which runs first, when it may give way
    /// to the operator's methods.
    pub in_place: Option<FunctionId>,
    /// When the right operand's class has no reflected method, the classes derived from it
    /// that define one, each with it: the one of the right object's class runs where the
    /// reflected method would (CLS-07).
    pub reflected_below: Vec<(super::ClassId, FunctionId)>,
    /// The operator, which decides the order of the methods and what follows the last.
    pub kind: OperatorKind,
}

/// The kind of operator an [`OperatorCall`] calls the methods of, as CPython orders the
/// methods and treats operands that every method gives way for (CLS-21, ADR-0038).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorKind {
    /// An arithmetic operator, or an augmented assignment, by the symbol its `TypeError`
    /// names: the reflected method runs only for operands of different classes, and first only
    /// when the right operand's class derives from the left's and defines the method again.
    Arithmetic(&'static str),
    /// `<`, `<=`, `>` or `>=`, by its symbol: the reflected method runs first when the right
    /// operand's class derives from the left's; operands no method orders raise `TypeError`.
    Ordering(&'static str),
    /// `==`, or `!=` when `different`: ordered as an ordering, then `is`, or `is not`.
    Equality {
        /// Whether the operands no method compares are `is not` rather than `is`.
        different: bool,
    },
}

/// What a comparison of a variable with constants shows of the variable when it holds and
/// when it fails (TYP-28, ADR-0110).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiteralTest {
    /// The variable.
    pub variable: SymbolId,
    /// What is known of it where the comparison holds.
    pub holds: LiteralOutcome,
    /// What is known of it where the comparison fails.
    pub fails: LiteralOutcome,
}

/// What a comparison of a variable with constants shows of the variable where it holds, or
/// where it fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiteralOutcome {
    /// The position of its narrowed type in the function's table of narrowed types.
    pub narrowed: Option<u32>,
    /// Whether the variable, optional, is not `None` there.
    pub not_none: bool,
    /// Whether the comparison may come out this way, as the literal types decide it; the
    /// check of an overloaded function's body against an overload reads it (TYP-29).
    pub reached: bool,
}

/// A call of a `TypeGuard` or `TypeIs` function tested as the `isinstance` test of its first
/// argument (TYP-31, ADR-0114).
#[derive(Clone, Debug, PartialEq)]
pub struct GuardCall {
    /// The call, which gives the test's result.
    pub call: TypedExpr,
    /// Whether the function is a `TypeIs` one, whose result is the test's exactly; a
    /// `TypeGuard` one's true result alone narrows.
    pub exact: bool,
    /// The function as a message names it, such as `the TypeIs[int] function is_int`.
    pub shown: String,
    /// Where the call is true, the store of the variable's container converted to the
    /// guard's type, as an `Any` value converts (ADR-0127), before the test reads it: the same
    /// object when it holds its items as declared, a new one otherwise (TYP-37, ADR-0159).
    pub converts: Option<TypedExpr>,
}

/// `isinstance(value, classes)`, with what the checker could decide when the program is
/// compiled (CLS-09).
#[derive(Clone, Debug, PartialEq)]
pub struct IsInstanceTest {
    /// The value, evaluated once.
    pub value: TypedExpr,
    /// Whether `None`, for an optional value, is an instance of one of the classes: `NoneType`
    /// or `object` is among them.
    pub none_matches: bool,
    /// Whether every value of the static type that is not `None` is an instance of one of the
    /// classes.
    pub always: bool,
    /// The classes the value's class decides, and the kinds of the runtime's own objects
    /// that pass, tested when the program runs, when `always` is false.
    pub checks: Vec<MemberTest>,
    /// The position, in the function's table of narrowed types, of the type a true test gives
    /// the variable the value reads, when it narrows one (TYP-07).
    pub narrowed: Option<u32>,
    /// The position of the type a false test gives that variable: the members of a union no
    /// tested class takes in every case (TYP-07, TYP-14).
    pub otherwise: Option<u32>,
    /// For a union, each member in order: whether every value of it is an instance of one of
    /// the classes, and the tests its value's class decides (TYP-14).
    pub members: Vec<(bool, Vec<MemberTest>)>,
    /// For a call of a `TypeGuard` or `TypeIs` function, the call, whose result the test is,
    /// with the test showing it borne out when the program runs (TYP-31).
    pub guard: Option<Box<GuardCall>>,
    /// The classes held in values, each a type object evaluated after `value`, which the
    /// value's class is tested against when the program runs (CLS-18, ADR-0084).
    pub held: Vec<TypedExpr>,
}

/// The test of a checked `cast` (TYP-24): the value with the classes that find it a `T`, and
/// `T` as TyPy writes it, which the `TypeError` names.
#[derive(Clone, Debug, PartialEq)]
pub struct CastCheck {
    /// The value and its test.
    pub test: IsInstanceTest,
    /// The cast's type, written as messages write types.
    pub target: String,
    /// True when the value is an `Any` converted to a declared type, whose message names
    /// `Any` rather than a cast (TYP-25, ADR-0125).
    pub from_any: bool,
}

/// What a call with a `key` does with the items of its list (FUN-05).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyedOperation {
    /// `sorted`: a new list of the items, ordered by their keys.
    Sorted,
    /// `list.sort`: the list's own items ordered by their keys.
    Sort,
    /// `min`: the first item of the smallest key.
    Min,
    /// `max`: the first item of the largest key.
    Max,
}

/// An operation on a variable that holds a union of objects, checked once for each member
/// with the variable narrowed to it (TYP-14, ADR-0027).
#[derive(Clone, Debug, PartialEq)]
pub struct EachMember {
    /// The read of the variable, whose object decides which member it is.
    pub value: TypedExpr,
    /// Each member's test with the operation checked for it; without `otherwise`, the last
    /// runs when no test before it holds.
    pub arms: Vec<(MemberTest, TypedExpr)>,
    /// What runs when no arm's test holds, for an `Any` value, whose type may be any; every
    /// arm is then tested (TYP-25, ADR-0125).
    pub otherwise: Option<Box<TypedExpr>>,
}

/// An operation on a built-in collection an `Any` value holds, which the runtime performs by
/// the item kind the collection records, raising CPython's error for any other object (TYP-25,
/// ADR-0126).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionOperation {
    /// `container[key]`, an object.
    GetItem,
    /// `container[key] = value`.
    SetItem,
    /// `len(container)`, an `int`.
    Length,
    /// `value in container`, a `bool`; its operands are the container, then the value.
    Contains,
    /// Raises CPython's `AttributeError` unless the container has the method its name, the
    /// first operand, names; the second operand is the container.
    MethodFound,
    /// `container.name(*arguments, **keywords)`, an object; its operands are the name, the
    /// container, a list of the arguments and a dict of the keywords.
    Method,
    /// `left < right`, or another ordering, of two objects, a `bool`; its operands are the
    /// two objects and the comparison's code, numbered as TyIR's `Comparison::code`.
    Order,
    /// A bound of a slice read from an object, an `int | None`.
    SliceBound,
    /// `left symbol right`, an object; its operands are the two objects and the operator's
    /// symbol, such as `+=` for an augmented one.
    Binary,
    /// `container[lower:upper:step]`, an object; its operands are the container and the three
    /// bounds, each `None` when it is missing.
    Slice,
    /// `sum(iterable, start)`, an object; its operands are the iterable and the start.
    Sum,
    /// `dict(iterable)`, a dict of open keys and values; its operand is the iterable.
    Dict,
    /// `reversed(sequence)`, an iterator as an object, which a program goes over through an
    /// iterator that boxes its items.
    Reversed,
    /// The iterator `next` steps for an `Any` value, an `Iterator[Any]` that shares its
    /// position; its operand is the value.
    AsIterator,
    /// `callee(*arguments, **keywords)` of an `Any` value, an object; its operands are the
    /// callee, a list of the positional arguments and a dict of the keyword arguments
    /// (ADR-0128).
    Call,
    /// `del container[key]`; its operands are the container and the key, a slice object for
    /// a slice.
    DeleteItem,
    /// The dict of a display with the entries of a mapping added, as `{**mapping}` adds them;
    /// its operands are the dict, of open keys and values, and the mapping.
    Merge,
    /// `isinstance(value, classes)`, a `bool` as an object; its operands are the value and
    /// the classes.
    IsInstance,
    /// `issubclass(class, classes)`, a `bool` as an object; its operands are the class and
    /// the classes.
    IsSubclass,
    /// `list.sort(key=..., reverse=...)`, `None`; its operands are the list, `reverse` as an
    /// object, which the runtime reads by its truth, and the list of the items' keys, in the
    /// items' order.
    SortKeyed,
}

/// An operation on `Any` values whose failure CPython reports with the types of the values
/// it was given (TYP-25, ADR-0125).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnyOperation {
    /// Reading the attribute, or calling the method, of this name.
    Attribute(String),
    /// Assigning the attribute of this name.
    Store(String),
    /// A unary operator, by its symbol, such as `-`.
    Unary(&'static str),
    /// A builtin, by its name, such as `abs`, given a value of a type it does not take.
    Builtin(&'static str),
}

/// How the runtime finds that the object a union holds is of one member (TYP-14).
#[derive(Clone, Debug, PartialEq)]
pub enum MemberTest {
    /// The object is an instance of this class.
    Class(crate::types::TypeObjectOf),
    /// The object's class is this class itself, as `type(x) is C` tests (TYP-23).
    Exact(crate::types::TypeObjectOf),
    /// The object is this class itself, a class held as `object` or `Any` (CLS-39).
    Identical(crate::types::TypeObjectOf),
    /// The object's header says it is of this kind of the runtime's own objects, which have
    /// no type object to test against.
    Kind(RuntimeKind),
    /// The object is the container `shape` describes, holding its items as declared, so it is
    /// read as that type as the same object (TYP-37, ADR-0159); `classes` is the list of the
    /// type objects the shape names.
    Container {
        /// The shape the runtime reads, as an `Any` value's conversion writes it (ADR-0127).
        shape: String,
        /// A list display of the type objects the shape names.
        classes: Box<TypedExpr>,
    },
}

/// A kind of the runtime's own objects, told apart by the type ID in their header.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuntimeKind {
    /// An iterator.
    Iterator,
    /// A generator (TYP-21).
    Generator,
    /// A traceback.
    Traceback,
    /// A module object.
    Module,
    /// A file, text or binary.
    File,
    /// A type alias.
    TypeAlias,
    /// `sys.version_info`.
    VersionInfo,
    /// `NotImplemented`.
    NotImplemented,
}

impl TypedExpr {
    /// Returns the expression's operands in source order, the expressions it evaluates directly.
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "one arm per expression kind")]
    pub fn operands(&self) -> Vec<&TypedExpr> {
        match &self.kind {
            TypedExprKind::Constant(_)
            | TypedExprKind::Local(_)
            | TypedExprKind::ModuleVariable(_)
            | TypedExprKind::ModuleAttribute { .. }
            | TypedExprKind::Submodule(_)
            | TypedExprKind::ModuleName
            | TypedExprKind::TypeObject(_)
            | TypedExprKind::TypeAliasObject(_)
            | TypedExprKind::TypingValue(_)
            | TypedExprKind::NewTypeAlias(_)
            | TypedExprKind::FunctionValue(_)
            | TypedExprKind::Capture(_)
            | TypedExprKind::RunningFunction
            | TypedExprKind::CellRead(_)
            | TypedExprKind::CellObject(_)
            | TypedExprKind::CapturedCell(_)
            | TypedExprKind::CapturedCellObject(_)
            | TypedExprKind::ClassVariable(_)
            | TypedExprKind::NotImplemented
            | TypedExprKind::Received
            | TypedExprKind::DelegatedItem
            | TypedExprKind::DelegatedResult
            | TypedExprKind::ForeignLibrary(_)
            | TypedExprKind::SysValue(_) => Vec::new(),
            TypedExprKind::Binary { left, right, .. }
            | TypedExprKind::Index {
                value: left,
                index: right,
            } => {
                vec![left, right]
            }
            TypedExprKind::Unary { operand, .. }
            | TypedExprKind::TupleOf(operand)
            | TypedExprKind::Raise(operand)
            | TypedExprKind::Hash(operand)
            | TypedExprKind::ByteOf(operand)
            | TypedExprKind::TupleItem { tuple: operand, .. }
            | TypedExprKind::TupleSlice { tuple: operand, .. }
            | TypedExprKind::SliceBound { slice: operand, .. } => {
                vec![operand]
            }
            TypedExprKind::Tuple(items)
            | TypedExprKind::List(items)
            | TypedExprKind::Set(items)
            | TypedExprKind::ForeignCall {
                arguments: items, ..
            } => items.iter().collect(),
            TypedExprKind::ListItem { list, index } => vec![list, index],
            TypedExprKind::CallValue { callee, arguments } => {
                std::iter::once(callee.as_ref()).chain(arguments).collect()
            }
            TypedExprKind::CallValueUnpacked {
                callee,
                fixed,
                rest,
            } => std::iter::once(callee.as_ref())
                .chain(fixed)
                .chain(std::iter::once(rest.as_ref()))
                .collect(),
            TypedExprKind::CaptureOf { closure, .. } => vec![closure],
            TypedExprKind::Lambda { captures, .. } => captures.iter().collect(),
            TypedExprKind::CallNested {
                closure, arguments, ..
            } => std::iter::once(closure.as_ref())
                .chain(arguments.iter().map(|argument| &argument.value))
                .collect(),
            TypedExprKind::Keyed {
                list,
                key,
                option,
                option_first,
                ..
            } => {
                let (first, second) = if *option_first {
                    (option.as_deref(), Some(key.as_ref()))
                } else {
                    (Some(key.as_ref()), option.as_deref())
                };
                std::iter::once(list.as_ref())
                    .chain(first)
                    .chain(second)
                    .collect()
            }
            TypedExprKind::ListOf(source)
            | TypedExprKind::SetOf(source)
            | TypedExprKind::DictOf(source) => source.expressions(),
            TypedExprKind::Spread { parts, .. } => parts
                .iter()
                .flat_map(|part| match part {
                    SpreadPart::Item(item) => vec![item],
                    SpreadPart::Each(source) | SpreadPart::Widened { source, .. } => {
                        source.expressions()
                    }
                })
                .collect(),
            TypedExprKind::DictSpread(parts) => parts
                .iter()
                .flat_map(|part| match part {
                    DictPart::Entry(key, value) => vec![key, value],
                    DictPart::Merge(dict) => vec![dict],
                })
                .collect(),
            TypedExprKind::DictWith { source, entries } => source
                .iter()
                .flat_map(|source| source.expressions())
                .chain(entries.iter().map(|(_, value)| value))
                .collect(),
            TypedExprKind::DictFromKeys { source, value } => source
                .expressions()
                .into_iter()
                .chain(value.as_deref())
                .collect(),
            TypedExprKind::Dict { keys, values } => keys
                .iter()
                .zip(values)
                .flat_map(|(key, value)| [key, value])
                .collect(),
            TypedExprKind::DictItem { dict, key } => vec![dict, key],
            // A guard's call runs before the test reads its value (TYP-31).
            TypedExprKind::IsInstance(test) => test
                .guard
                .iter()
                .map(|guard| &guard.call)
                .chain(std::iter::once(&test.value))
                .chain(&test.held)
                .collect(),
            TypedExprKind::Cast(cast) => vec![&cast.test.value],
            TypedExprKind::IsSubclass { class, bases } => {
                std::iter::once(class.as_ref()).chain(bases).collect()
            }
            TypedExprKind::EachMember(each) => std::iter::once(&each.value)
                .chain(each.arms.iter().map(|(_, body)| body))
                .chain(each.otherwise.as_deref())
                .collect(),
            TypedExprKind::AnyFailure { operands, .. }
            | TypedExprKind::AnyCollection { operands, .. } => operands.iter().collect(),
            TypedExprKind::AnyToContainer { value, classes, .. } => vec![value, classes],
            TypedExprKind::AnyBind {
                arguments,
                keywords,
                defaults,
                ..
            } => vec![arguments, keywords, defaults],
            TypedExprKind::Stored { target, value } => std::iter::once(value.as_ref())
                .chain(target.object())
                .collect(),
            TypedExprKind::OperatorCall(call) => vec![&call.left, &call.right],
            TypedExprKind::IterContains {
                value,
                source,
                test,
                ..
            } => std::iter::once(value.as_ref())
                .chain(source.expressions())
                .chain(std::iter::once(test.as_ref()))
                .collect(),
            TypedExprKind::Wrap(inner)
            | TypedExprKind::AnyIterator(inner)
            | TypedExprKind::CheckedLength(inner)
            | TypedExprKind::Upcast(inner)
            | TypedExprKind::Downcast(inner)
            | TypedExprKind::Unwrap(inner)
            | TypedExprKind::AsIterable(inner)
            | TypedExprKind::AsIterator(inner)
            | TypedExprKind::Lazy { value: inner, .. }
            | TypedExprKind::BoundMethod { object: inner, .. }
            | TypedExprKind::ProtocolMethod { object: inner, .. }
            | TypedExprKind::ChosenFunction { object: inner, .. }
            | TypedExprKind::Named { value: inner, .. } => vec![inner],
            TypedExprKind::PercentFormat { values, .. }
            | TypedExprKind::MathOfList { values, .. } => vec![values],
            TypedExprKind::MathCall { arguments, .. }
            | TypedExprKind::SystemCall { arguments, .. } => arguments.iter().collect(),
            TypedExprKind::Open { path, options, .. } => [
                Some(path),
                options.mode.as_ref(),
                options.buffering.as_ref(),
                options.newline.as_ref(),
                options.closefd.as_ref(),
            ]
            .into_iter()
            .flatten()
            .map(Box::as_ref)
            .collect(),
            TypedExprKind::SysExit(value)
            | TypedExprKind::Input(value)
            | TypedExprKind::RecursionLimit(value) => value.iter().map(Box::as_ref).collect(),
            TypedExprKind::ExceptionArguments { exception, .. } => vec![exception],
            TypedExprKind::Sequence { first, then } => vec![first, then],
            TypedExprKind::CData(cdata) => cdata.expressions(),
            TypedExprKind::FileAttribute { file, .. } => vec![file],
            TypedExprKind::PercentDynamic { format, values } => vec![format, values],
            TypedExprKind::ExceptionPart {
                exception,
                operation,
                ..
            } => match operation {
                PartOperation::Equal(other) => vec![exception, other],
                _ => vec![exception],
            },
            TypedExprKind::Comprehension {
                element,
                value,
                generators,
            } => std::iter::once(element.as_ref())
                .chain(value.as_deref())
                .chain(generators.iter().flat_map(|generator| {
                    generator
                        .source
                        .expressions()
                        .into_iter()
                        .chain(&generator.conditions)
                }))
                .collect(),
            TypedExprKind::IterableBuiltin {
                iterable, option, ..
            } => std::iter::once(iterable.as_ref())
                .chain(option.as_deref())
                .collect(),
            TypedExprKind::Slice {
                value,
                lower,
                upper,
                step,
            } => std::iter::once(value.as_ref())
                .chain(lower.as_deref())
                .chain(upper.as_deref())
                .chain(step.as_deref())
                .collect(),
            TypedExprKind::Method {
                receiver,
                arguments,
                ..
            } => std::iter::once(receiver.as_ref())
                .chain(arguments.iter().map(|argument| &argument.value))
                .collect(),
            TypedExprKind::BoolOp { values, .. }
            | TypedExprKind::Builtin {
                arguments: values, ..
            } => values.iter().collect(),
            TypedExprKind::Compare {
                left, comparators, ..
            } => std::iter::once(left.as_ref()).chain(comparators).collect(),
            TypedExprKind::IfExp { test, body, orelse } => vec![test, body, orelse],
            TypedExprKind::NoneChecked { value, raised } => vec![value, raised],
            TypedExprKind::Call { arguments, .. } | TypedExprKind::New { arguments, .. } => {
                arguments.iter().map(|argument| &argument.value).collect()
            }
            TypedExprKind::Attribute { object, .. }
            | TypedExprKind::TypeOf(object)
            | TypedExprKind::TypeName(object)
            | TypedExprKind::TypeAliasPart { alias: object, .. } => vec![object],
            TypedExprKind::VersionRead { value, result } => vec![value, result],
            TypedExprKind::NewException {
                arguments, init, ..
            } => arguments
                .iter()
                .chain(
                    init.iter()
                        .flat_map(|init| init.arguments.iter().map(|argument| &argument.value)),
                )
                .collect(),
            TypedExprKind::Iter(source) | TypedExprKind::Reversed(source) => vec![source],
            TypedExprKind::Next {
                iterator, default, ..
            } => std::iter::once(iterator.as_ref())
                .chain(default.as_deref())
                .collect(),
            TypedExprKind::SetArguments {
                exception,
                arguments,
            } => std::iter::once(exception.as_ref())
                .chain(arguments)
                .collect(),
            TypedExprKind::FString(parts) => crate::typed::dump::fstring_values(parts),
            TypedExprKind::NewExceptionUnpacked(call) => call.expressions(),
            TypedExprKind::ZipMany { iterables, strict } => std::iter::once(iterables.as_ref())
                .chain(strict.as_deref())
                .collect(),
            TypedExprKind::Print(call) => call
                .values
                .iter()
                .chain(&call.sep)
                .chain(&call.end)
                .chain(&call.file)
                .chain(&call.flush)
                .chain(&call.options)
                .collect(),
        }
    }
}

/// A part of an exception that may hold any value (EXC-11, EXC-13, ADR-0030).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExceptionPart {
    /// `exception.args`, the tuple of its arguments.
    Arguments,
    /// `system_exit.code`: `None`, its one argument, or the tuple of its arguments.
    Code,
}

/// What a program does with a part of an exception.
#[derive(Clone, Debug, PartialEq)]
pub enum PartOperation {
    /// `str` of it, or `repr` when `repr`.
    Text {
        /// Whether it is `repr`.
        repr: bool,
    },
    /// `len` of `args`.
    Length,
    /// Its truth.
    Truth,
    /// Whether it equals the value.
    Equal(Box<TypedExpr>),
}

/// An attribute of a text file (LIB-14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAttribute {
    /// `name`: the path it was opened with, or `<stdin>`, `<stdout>` or `<stderr>`.
    Name,
    /// `mode`: the mode as written to `open`, or `r` or `w` for a standard file.
    Mode,
    /// `closed`: whether the file is closed.
    Closed,
    /// `name` of a file opened for a file descriptor: that descriptor, an `int`.
    Descriptor,
}

impl FileAttribute {
    /// Returns the attribute `name` names, with its type.
    #[must_use]
    pub fn named(name: &str) -> Option<(Self, crate::types::Type)> {
        use crate::types::Type;
        match name {
            "name" => Some((Self::Name, Type::Str)),
            "mode" => Some((Self::Mode, Type::Str)),
            "closed" => Some((Self::Closed, Type::Bool)),
            _ => None,
        }
    }
}

/// The arguments of `open` after its mode, as the runtime takes them (LIB-14).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct OpenOptions {
    /// `buffering`, when given and not -1.
    pub buffering: Option<Box<TypedExpr>>,
    /// `encoding` as written, which the file's `repr` shows; `None` for `None` or not given.
    pub encoding: Option<String>,
    /// The codec `encoding` names, numbered as the runtime takes it.
    pub codec: i64,
    /// The error handler `errors` names, numbered as the runtime takes it.
    pub handler: i64,
    /// `newline`, when given and not `None`.
    pub newline: Option<Box<TypedExpr>>,
    /// The mode, when it is not a literal: a text mode the runtime reads (ADR-0031).
    pub mode: Option<Box<TypedExpr>>,
    /// `closefd`, when given and not the literal `True`.
    pub closefd: Option<Box<TypedExpr>>,
}
