//! Statements after checking.

use typy_diagnostics::Span;
use typy_source::syntax::BinaryOperator;

use super::FunctionId;
use super::expression::TypedExpr;
use super::symbol::SymbolId;
use crate::types::Type;

/// Where an assignment stores its value: a variable, or a tuple of targets that the value is
/// unpacked into, item by item (SMT-02).
#[derive(Clone, Debug, PartialEq)]
pub enum AssignTarget {
    /// A variable.
    Name(SymbolId),
    /// A target that takes the value converted to the union it holds (TYP-16): the value is
    /// stored in the hidden variable `holder`, and `value`, which reads it, is what `target`
    /// is assigned.
    Converted {
        /// The hidden variable that holds the value.
        holder: SymbolId,
        /// The value converted, read from `holder`.
        value: Box<TypedExpr>,
        /// The item or entry assigned.
        target: Box<AssignTarget>,
    },
    /// One target for each item of a tuple value.
    Tuple(Vec<AssignTarget>),
    /// Targets for the values of an iterable, `a, *rest, b = source` (SMT-02, EXP-17):
    /// `before` take the first values and `after` the last, and `rest`, when there is one, a
    /// new list of the values between them. `item` is the type of the values, or, for a
    /// tuple of a fixed number of items, of those `rest` takes.
    Unpack {
        /// The targets of the first values.
        before: Vec<AssignTarget>,
        /// The starred target, which takes a list of the values between.
        rest: Option<Box<AssignTarget>>,
        /// The targets of the last values.
        after: Vec<AssignTarget>,
        /// The type of the values.
        item: Type,
    },
    /// An item of a list, `list[index] = value`; the list and the index are evaluated after the
    /// value, as CPython does (DAT-07).
    Item {
        /// The list.
        list: Box<TypedExpr>,
        /// The position, counted from the end when negative.
        index: Box<TypedExpr>,
    },
    /// A slice of a list, `list[lower:upper:step] = items`, which the items of a list replace;
    /// the list and the bounds are evaluated after the value, as CPython does (DAT-13).
    Slice {
        /// The list.
        list: Box<TypedExpr>,
        /// The start, if given.
        lower: Option<Box<TypedExpr>>,
        /// The stop, if given.
        upper: Option<Box<TypedExpr>>,
        /// The step, if given.
        step: Option<Box<TypedExpr>>,
    },
    /// An attribute of an instance, `object.name = value`, by its position in the class's
    /// attributes; the object is evaluated after the value, as CPython does (CLS-01).
    Attribute {
        /// The instance.
        object: Box<TypedExpr>,
        /// The attribute's position.
        index: usize,
    },
    /// A target reached through a module bound by a lazy import, `module.name = value`: the
    /// import runs first, as loading the module's name runs it in CPython (MOD-11).
    Lazy {
        /// The function of the lazy import.
        reify: super::function::FunctionId,
        /// The target itself.
        target: Box<AssignTarget>,
    },
    /// An entry of a dict, `dict[key] = value`; the dict and the key are evaluated after the
    /// value, as CPython does (DAT-09).
    Entry {
        /// The dict.
        dict: Box<TypedExpr>,
        /// The key.
        key: Box<TypedExpr>,
    },
    /// The value or an item of a `ctypes` object, `object.value = value` or
    /// `object[index] = value`; the object and the index are evaluated after the value, as
    /// CPython does (FFI-03).
    CData {
        /// The scalar, pointer or array.
        object: Box<TypedExpr>,
        /// What is written.
        place: super::cdata::CDataPlace,
    },
    /// An attribute of an `Any` value, `object.name = value`, which the value's type picks
    /// when the program runs: the value is stored in the hidden variable `holder`, which each
    /// arm of `dispatch` reads (TYP-25, ADR-0125).
    Dispatched {
        /// The hidden variable that holds the value.
        holder: SymbolId,
        /// The assignment checked for each type the object may have.
        dispatch: Box<super::expression::TypedExpr>,
    },
    /// A property, `object.name = value`, through its setter; the object is evaluated after
    /// the value, as CPython does (CLS-06).
    Property {
        /// The instance.
        object: Box<TypedExpr>,
        /// The setter, which takes the instance and the value.
        setter: super::function::FunctionId,
        /// The type of the value assigned, converted to the setter's parameter.
        value: crate::types::Type,
    },
}

impl AssignTarget {
    /// Returns the instance an attribute or a property target stores into, when it is one.
    #[must_use]
    pub fn object(&self) -> Option<&super::expression::TypedExpr> {
        match self {
            Self::Attribute { object, .. } | Self::Property { object, .. } => Some(object),
            _ => None,
        }
    }

    /// Returns the targets an unpacking target holds, in order, or none for any other.
    #[must_use]
    pub fn nested(&self) -> Vec<&Self> {
        match self {
            Self::Tuple(targets) => targets.iter().collect(),
            Self::Unpack {
                before,
                rest,
                after,
                ..
            } => before
                .iter()
                .chain(rest.as_deref())
                .chain(after.iter())
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// One `for target in source if condition ...` clause of a comprehension (EXP-12).
#[derive(Clone, Debug, PartialEq)]
pub struct Generator {
    /// What each value is bound to, in the comprehension's own scope.
    pub target: AssignTarget,
    /// What the clause goes over.
    pub source: LoopSource,
    /// The conditions a value must meet, tested in order, each a truth test.
    pub conditions: Vec<super::expression::TypedExpr>,
}

/// How a `with` statement enters and leaves its context manager (CST-05).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WithProtocol {
    /// An instance of a class with `__enter__` and `__exit__`.
    Methods {
        /// Its class's `__enter__`.
        enter: super::function::FunctionId,
        /// Its class's `__exit__`.
        exit: super::function::FunctionId,
    },
    /// A text file: entering checks it is open and gives the file, and leaving closes it
    /// (ADR-0019).
    TextFile,
}

/// What a `for` loop goes over (CST-03, LIB-02). A sequence is read as CPython's list
/// iterator reads it: each step checks the length again, so a list that grows or shrinks in
/// the body changes how many steps there are.
#[derive(Clone, Debug, PartialEq)]
pub enum LoopSource {
    /// The items of a list, or the characters of a `str`.
    Items(TypedExpr),
    /// `reversed(sequence)`: the items from the last to the first.
    Reversed(TypedExpr),
    /// `range(start, stop, step)`, or `reversed` of one: the arguments are evaluated once, in
    /// order, and a zero step raises `ValueError`, as `range()` does.
    Range {
        /// The first value, 0 when `range` is given only a stop.
        start: Box<TypedExpr>,
        /// The value the range stops before.
        stop: Box<TypedExpr>,
        /// The step, 1 when it is not given.
        step: Box<TypedExpr>,
        /// True for `reversed(range(...))`.
        reversed: bool,
    },
    /// `enumerate(source, start)`: a count from `start`, with each value of `source`.
    Enumerate {
        /// What is counted.
        source: Box<LoopSource>,
        /// The first count.
        start: TypedExpr,
    },
    /// An instance of a class with `__iter__`: `__iter__` is called once, then the `__next__`
    /// of what it returns until that raises `StopIteration` (CST-08).
    Protocol {
        /// The instance.
        iterable: Box<TypedExpr>,
        /// Its class's `__iter__`.
        iter: super::function::FunctionId,
        /// The `__next__` of the class `__iter__` returns.
        next: super::function::FunctionId,
        /// What `__iter__` returns.
        iterator: Type,
        /// What `__next__` returns.
        item: Type,
    },
    /// `zip(first, second, ...)`: a tuple of one value from each source, until one ends. With
    /// `strict` true, sources of different lengths raise `ValueError`.
    Zip {
        /// The sources, in order.
        sources: Vec<LoopSource>,
        /// The `strict` argument, when given.
        strict: Option<TypedExpr>,
    },
}

impl LoopSource {
    /// Returns every expression of the source, in the order they are evaluated.
    #[must_use]
    pub fn expressions(&self) -> Vec<&TypedExpr> {
        match self {
            Self::Items(sequence) | Self::Reversed(sequence) => vec![sequence],
            Self::Protocol { iterable, .. } => vec![iterable],
            Self::Range {
                start, stop, step, ..
            } => vec![start.as_ref(), stop.as_ref(), step.as_ref()],
            Self::Enumerate { source, start } => {
                let mut expressions = source.expressions();
                expressions.push(start);
                expressions
            }
            Self::Zip { sources, strict } => sources
                .iter()
                .flat_map(Self::expressions)
                .chain(strict)
                .collect(),
        }
    }

    /// Returns the type of what one step gives.
    #[must_use]
    pub fn item_type(&self) -> Type {
        match self {
            Self::Range { .. } => Type::Int,
            Self::Protocol { item, .. } => item.clone(),
            Self::Items(sequence) | Self::Reversed(sequence) => match &sequence.ty {
                Type::Bytes | Type::Bytearray | Type::Range => Type::Int,
                file if file.is_file() => file.file_line().unwrap_or(Type::Error),
                Type::Set(item)
                | Type::Dict(item, _)
                | Type::Iterator(item)
                | Type::Iterable(item) => item.as_ref().clone(),
                Type::DictView(view, key, value) => view.item(key, value),
                // A `ctypes` array gives the value of each item (FFI-03).
                Type::CData(crate::ctypes::CData::Array(item, _)) => item.result_type(),
                other => other
                    .sequence_item()
                    .cloned()
                    .unwrap_or_else(|| other.clone()),
            },
            Self::Enumerate { source, .. } => Type::Tuple(vec![Type::Int, source.item_type()]),
            Self::Zip { sources, .. } => Type::Tuple(sources.iter().map(Self::item_type).collect()),
        }
    }
}

/// A name an import binds to a value.
#[derive(Clone, Debug, PartialEq)]
pub enum ImportBinding {
    /// A variable bound to a module object.
    Module {
        /// The variable.
        target: SymbolId,
        /// The module.
        module: String,
    },
    /// A variable bound to the value a module variable of `module` has, which raises
    /// `ImportError` while unbound.
    Value {
        /// The variable.
        target: SymbolId,
        /// The module that holds the value.
        module: String,
        /// The module variable whose value it takes.
        source: SymbolId,
    },
    /// A variable bound to a value of a built-in module, such as `math.pi` or `sys.argv`.
    Expression {
        /// The variable.
        target: SymbolId,
        /// The value.
        value: TypedExpr,
    },
}

impl ImportBinding {
    /// Returns the variable the binding assigns.
    #[must_use]
    pub const fn target(&self) -> SymbolId {
        match self {
            Self::Module { target, .. }
            | Self::Value { target, .. }
            | Self::Expression { target, .. } => *target,
        }
    }
}

/// A statement after checking.
#[derive(Clone, Debug, PartialEq)]
#[allow(
    missing_docs,
    reason = "each variant is the Python statement of the same name"
)]
pub enum TypedStmt {
    /// `a = b = value`: the value is evaluated once, then bound to each target in order.
    Assign {
        targets: Vec<AssignTarget>,
        value: TypedExpr,
        span: Span,
    },
    /// `target op= value`: an item target evaluates its list and index once, then reads the item
    /// before the value is evaluated, as CPython does. A list target with `+=` or `*=` changes
    /// the list in place.
    AugAssign {
        target: AssignTarget,
        operator: BinaryOperator,
        value: TypedExpr,
        span: Span,
    },
    Expr {
        value: TypedExpr,
        span: Span,
    },
    Return {
        value: Option<TypedExpr>,
        span: Span,
    },
    /// `yield value`: the generator gives `value` and stops until its next step (SMT-11,
    /// ADR-0063). In `target = yield value`, the next step starts with the assignment of what
    /// it received, a `Received` expression.
    Yield {
        value: TypedExpr,
        received: Option<Box<TypedStmt>>,
        span: Span,
    },
    /// `yield from source` (SMT-11, PEP 380): the generator yields each item `source`
    /// yields, as `item`, a `DelegatedItem` held as the generator's item type, passes on
    /// what resumes it, and then, in `target = yield from source`, runs `received`, the
    /// assignment of what `source` returned, a `DelegatedResult`.
    YieldFrom {
        source: TypedExpr,
        item: TypedExpr,
        received: Option<Box<TypedStmt>>,
        span: Span,
    },
    /// `with manager as target: body`: `__enter__` gives what the target binds, and `__exit__`
    /// runs on every way out of the body; when it may return a true value, it may suppress an
    /// exception (CST-05). Several items nest.
    With {
        manager: TypedExpr,
        protocol: WithProtocol,
        suppresses: bool,
        target: Option<AssignTarget>,
        body: Vec<TypedStmt>,
        span: Span,
    },
    /// `del target, ...`: each target, a list item, a list slice or a dict key, is removed in
    /// order (SMT-05).
    Delete {
        targets: Vec<TypedExpr>,
        span: Span,
    },
    /// `assert test, message`: when the test is false, the exception, an `AssertionError` of
    /// the message, is raised (SMT-04).
    Assert {
        test: TypedExpr,
        exception: TypedExpr,
        span: Span,
    },
    /// `try` with its `except` clauses, its `else` block and its `finally` block (CST-04).
    Try {
        body: Vec<TypedStmt>,
        handlers: Vec<TypedHandler>,
        orelse: Vec<TypedStmt>,
        finalbody: Vec<TypedStmt>,
        span: Span,
    },
    /// `raise exception`, with its cause; a class is called with no arguments first. A bare
    /// `raise`, with no exception, raises the one being handled again (SMT-06, EXC-07).
    Raise {
        exception: Option<TypedExpr>,
        cause: RaiseCause,
        span: Span,
    },
    If {
        test: TypedExpr,
        body: Vec<TypedStmt>,
        orelse: Vec<TypedStmt>,
        span: Span,
    },
    While {
        test: TypedExpr,
        body: Vec<TypedStmt>,
        orelse: Vec<TypedStmt>,
        span: Span,
    },
    /// `match subject:` (CST-06): the hidden variable a subject other than a local is stored
    /// in first, with the subject, and each case, tried in order until one matches.
    Match {
        subject: Option<(SymbolId, TypedExpr)>,
        cases: Vec<TypedCase>,
        span: Span,
    },
    /// `for target in source`, over a sequence or a builtin that goes over sequences (CST-03).
    ForEach {
        target: AssignTarget,
        source: LoopSource,
        body: Vec<TypedStmt>,
        orelse: Vec<TypedStmt>,
        span: Span,
    },
    /// `for target in range(start, stop, step)`; the arguments are evaluated once, in order.
    ForRange {
        target: SymbolId,
        start: TypedExpr,
        stop: TypedExpr,
        step: TypedExpr,
        body: Vec<TypedStmt>,
        orelse: Vec<TypedStmt>,
        span: Span,
    },
    /// `import` or `from ... import`: each module, in order, is initialised unless it has
    /// begun, then each binding takes its value (SMT-07, MOD-03).
    Import {
        modules: Vec<String>,
        /// The functions of other modules' lazy imports of the names it reads, which run after
        /// the modules and before the names are bound (MOD-11).
        pending: Vec<FunctionId>,
        bindings: Vec<ImportBinding>,
        span: Span,
    },
    /// A lazy import: its names wait, unbound, until the first use of one runs its function
    /// in `reifies`, which runs the import for that name (MOD-06).
    LazyImport {
        reifies: Vec<FunctionId>,
        targets: Vec<SymbolId>,
        span: Span,
    },
    /// A nested `def`: a new function object of `function`, holding the value of each of
    /// `captures`, evaluated in order, is stored in the variable `target` (FUN-04, ADR-0061).
    FunctionDef {
        function: FunctionId,
        target: SymbolId,
        captures: Vec<TypedExpr>,
        span: Span,
    },
    Pass {
        span: Span,
    },
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
}

/// What `from` gives a raised exception (EXC-04).
#[derive(Clone, Debug, PartialEq)]
pub enum RaiseCause {
    /// No `from`: the exception keeps the context it is raised in.
    Absent,
    /// `from None`: no cause, and the context is left out of the report.
    None,
    /// `from cause`: an exception, or a class called with no arguments.
    Exception(TypedExpr),
}

/// One `except` clause: the classes it catches, in order, with `BaseException` for a bare
/// `except`; the name it binds, for its body only; and its body (EXC-01, EXC-09).
#[derive(Clone, Debug, PartialEq)]
pub struct TypedHandler {
    /// The classes the clause catches.
    pub classes: Vec<crate::exception::ExceptionClass>,
    /// The variable `as` binds, which holds the exception while the body runs.
    pub name: Option<SymbolId>,
    /// The clause's body.
    pub body: Vec<TypedStmt>,
    /// The whole clause.
    pub span: Span,
}

/// One case of a `match`: its pattern, its guard, read once the pattern matched and bound
/// its names, and its body (CST-06).
#[derive(Clone, Debug, PartialEq)]
pub struct TypedCase {
    /// What the pattern tests and binds.
    pub pattern: TypedPattern,
    /// The `if` condition, read once the pattern matched.
    pub guard: Option<TypedExpr>,
    /// The statements that run when the case matches.
    pub body: Vec<TypedStmt>,
}

/// What a pattern does, as tests of the subject and assignments of what it binds.
#[derive(Clone, Debug, PartialEq)]
pub enum TypedPattern {
    /// Matches when the test, a `bool`, is true.
    Test(TypedExpr),
    /// Always matches, and assigns the value to the variable.
    Bind(SymbolId, TypedExpr),
    /// Matches when each pattern matches, tried in order; none matches anything.
    All(Vec<TypedPattern>),
    /// Matches when one of the alternatives matches, the first that does.
    Any(Vec<TypedPattern>),
}

impl TypedPattern {
    /// Returns every expression the pattern reads, tests and bound values, in order.
    #[must_use]
    pub fn expressions(&self) -> Vec<&TypedExpr> {
        match self {
            Self::Test(value) | Self::Bind(_, value) => vec![value],
            Self::All(patterns) | Self::Any(patterns) => {
                patterns.iter().flat_map(Self::expressions).collect()
            }
        }
    }

    /// Returns the variables the pattern assigns.
    #[must_use]
    pub fn bound(&self) -> Vec<SymbolId> {
        match self {
            Self::Test(_) => Vec::new(),
            Self::Bind(symbol, _) => vec![*symbol],
            Self::All(patterns) | Self::Any(patterns) => {
                patterns.iter().flat_map(Self::bound).collect()
            }
        }
    }

    /// Returns whether the pattern matches every subject.
    #[must_use]
    pub fn always_matches(&self) -> bool {
        match self {
            Self::Test(_) => false,
            Self::Bind(..) => true,
            Self::All(patterns) => patterns.iter().all(Self::always_matches),
            Self::Any(patterns) => patterns.iter().any(Self::always_matches),
        }
    }
}
