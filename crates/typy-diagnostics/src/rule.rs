//! IDs of the specification's requirements that a diagnostic can name (DIA-03).

use std::fmt;

/// The ID of a requirement in `docs/requirements/srs.md`, such as `TYP-03`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RuleId(&'static str);

impl RuleId {
    /// The host has a C toolchain that can link for the target.
    pub const A_01: Self = Self("A-01");
    /// Project settings shall be read from `typy.toml`, and a command line flag shall override the same setting in the file.
    pub const CLI_07: Self = Self("CLI-07");
    /// `typy build --lib static` shall produce a static library and `--lib shared` a shared library.
    pub const CLI_09: Self = Self("CLI-09");
    /// The setting `python-floor` in `typy.toml` shall set the program's Python floor to one of `3.12`, `3.13`, `3.14` or `3.15`, and any other value shall be rejected.
    pub const CLI_12: Self = Self("CLI-12");
    /// A library build shall carry the release of the version that its module's `__version__`, or else `version` in `typy.toml`, gives in its file names, as Linux names libraries: `libNAME.so.X.Y` with the soname `libNAME.so.X`, and `libNAME.X.Y.a`, each with links of the names a linker finds.
    pub const CLI_13: Self = Self("CLI-13");
    /// The C linker driver, `ar` and `objcopy` that build for a target shall be the host's own tools for the host's target and the tools named after the target's GNU triple for another, such as `aarch64-linux-gnu-gcc`, unless `typy.toml` names others for that target.
    pub const CLI_14: Self = Self("CLI-14");
    /// Classes with methods and an `__init__` shall be accepted, with each instance attribute assigned in `__init__` or declared in the class body.
    pub const CLS_01: Self = Self("CLS-01");
    /// Adding an attribute that the class does not declare shall be rejected.
    pub const CLS_02: Self = Self("CLS-02");
    /// Single inheritance between user classes shall be accepted, with overriding methods type checked against the base.
    pub const CLS_04: Self = Self("CLS-04");
    /// `@dataclass`, including `frozen`, `order` and `field(default=...)`, shall be accepted.
    pub const CLS_05: Self = Self("CLS-05");
    /// `@property`, `@staticmethod` and `@classmethod` shall be accepted.
    pub const CLS_06: Self = Self("CLS-06");
    /// Operator methods such as `__add__`, `__eq__`, `__lt__`, `__len__`, `__getitem__` and `__contains__` shall be called for the matching operators.
    pub const CLS_07: Self = Self("CLS-07");
    /// `__str__` and `__repr__` shall be used by `str()`, `repr()`, `print()` and f-strings.
    pub const CLS_08: Self = Self("CLS-08");
    /// `isinstance` shall be accepted with a class or a tuple of classes.
    pub const CLS_09: Self = Self("CLS-09");
    /// Class variables, given a value in the class body, shall be accepted.
    pub const CLS_11: Self = Self("CLS-11");
    /// `type(x)` shall give the type object of the value `x`, and a class name or the name of a built-in type shall be its type object as a value; a type object shall print as `<class 'name'>`, give its name as `__name__`, and compare with `is`, `is not`, `==` and `!=`.
    pub const CLS_12: Self = Self("CLS-12");
    /// A class derived from an exception class shall be accepted with new methods and attributes and with its own `__init__`, `__str__` and `__repr__`; redefining another method of a base shall be rejected until CLS-04.
    pub const CLS_13: Self = Self("CLS-13");
    /// `super().__init__(...)` shall be accepted in the `__init__` of an exception class and shall set the exception's arguments; any other use of `super()` shall be rejected until 0.4.
    pub const CLS_14: Self = Self("CLS-14");
    /// `field(default_factory=f)` in a dataclass shall call `f`, a class or a function that takes no arguments, for each instance whose `__init__` is given no value for the field.
    pub const CLS_15: Self = Self("CLS-15");
    /// A dataclass that is frozen with `eq=True`, or given `unsafe_hash=True`, shall hash as the tuple of its fields, and one with `eq=True` that is neither shall be unhashable, as CPython's `dataclasses` writes `__hash__`.
    pub const CLS_16: Self = Self("CLS-16");
    /// `isinstance` and a class pattern shall accept a class held in a variable or computed.
    pub const CLS_18: Self = Self("CLS-18");
    /// `issubclass` shall be accepted with a class or a tuple of classes.
    pub const CLS_19: Self = Self("CLS-19");
    /// An augmented assignment to an instance shall call the class's in-place method, such as `__iadd__`, and the binary method when the class has none, as CPython does.
    pub const CLS_20: Self = Self("CLS-20");
    /// An operator or comparison method that returns `NotImplemented` shall give way to the reflected method, and then to CPython's default or its `TypeError`.
    pub const CLS_21: Self = Self("CLS-21");
    /// Comparison and hash methods that may raise, a chain such as `a < b < c` of instances, and an operator whose method and reflected method return different types shall be accepted.
    pub const CLS_22: Self = Self("CLS-22");
    /// `in` on an instance whose class has no `__contains__` shall iterate it, and an instance shall be sliced through its `__getitem__`, as CPython does.
    pub const CLS_23: Self = Self("CLS-23");
    /// The truth of an instance shall come from the `__bool__` or `__len__` of its own class, also where its static type is a base or a union that tests truth otherwise, and in `any` and `all`.
    pub const CLS_24: Self = Self("CLS-24");
    /// A class method shall be callable through an instance and through a subclass defined in another module, a class variable shall be assignable through a subclass, and a static method shall be callable through any expression that gives its class or an instance.
    pub const CLS_25: Self = Self("CLS-25");
    /// `super(Class, instance)` shall be accepted with any class of the instance's chain of bases.
    pub const CLS_26: Self = Self("CLS-26");
    /// A class derived from `typing.NamedTuple` shall be accepted, its fields read by name and by position.
    pub const CLS_27: Self = Self("CLS-27");
    /// `@dataclass` shall accept the options `kw_only` and `weakref_slot` and options given other than as `True` or `False`, `field` its options `init`, `repr`, `hash`, `compare`, `kw_only` and `metadata`, and a generic dataclass a field with a `default_factory`.
    pub const CLS_28: Self = Self("CLS-28");
    /// `super(Class, instance)` shall be accepted with an instance other than the method's own, and outside a method.
    pub const CLS_29: Self = Self("CLS-29");
    /// A class method of a generic class shall be callable through an instance.
    pub const CLS_30: Self = Self("CLS-30");
    /// A class variable shall be assignable through a variable that holds a class derived from the class that gives it, such as `cls` in a class method, giving that class one of its own.
    pub const CLS_31: Self = Self("CLS-31");
    /// An augmented assignment shall call the in-place method that only a class derived from its target's class defines, when the target holds an instance of that class.
    pub const CLS_32: Self = Self("CLS-32");
    /// An operator or comparison method that may return both `None` and `NotImplemented` shall be accepted.
    pub const CLS_33: Self = Self("CLS-33");
    /// An override whose parameter is held otherwise than its base method's, such as `int | None` for `int`, shall be accepted with a default of its own for that parameter.
    pub const CLS_34: Self = Self("CLS-34");
    /// A static method that overrides a method, or a method that overrides a static method, shall be accepted with a parameter or result held otherwise than the one it overrides.
    pub const CLS_35: Self = Self("CLS-35");
    /// `super()` shall be usable as a value: held in a variable, passed and returned.
    pub const CLS_36: Self = Self("CLS-36");
    /// A class decorator other than `@dataclass` shall be accepted when its type shows that it returns the class it is given.
    pub const CLS_38: Self = Self("CLS-38");
    /// A value of type `type[C]` that may hold a class derived from `C` shall be callable, and its class methods and class variables reachable through it, as CPython reaches those of the class it holds.
    pub const CLS_39: Self = Self("CLS-39");
    /// A class pattern with a class held in a variable shall accept positional sub-patterns, read by the `__match_args__` of the class it holds.
    pub const CLS_40: Self = Self("CLS-40");
    /// A named tuple made by a call, a subclass of a named tuple with `__new__`, `__init__` or attributes of its own, and a named tuple whose class defines `__len__`, `__getitem__`, `__iter__` or `__contains__` shall be accepted.
    pub const CLS_41: Self = Self("CLS-41");
    /// A named tuple shall have `_make` and `_field_defaults`, and its `_replace` shall be a value, be called through its class and take `**` arguments, as CPython's are and do.
    pub const CLS_43: Self = Self("CLS-43");
    /// A class derived from `enum.Enum`, `IntEnum`, `StrEnum`, `Flag` or `IntFlag` shall be accepted, with its members, `name`, `value`, `auto()`, iteration, `len`, lookup by value and by name, comparison, hashing and the `Flag` operators as CPython gives them (ADR-0093).
    pub const CLS_44: Self = Self("CLS-44");
    /// A class derived from `abc.ABC` shall accept `@abstractmethod`, and making an instance of a class that leaves an abstract method without an override shall be rejected where the class is named and raise CPython's `TypeError` otherwise (ADR-0093).
    pub const CLS_45: Self = Self("CLS-45");
    /// A class method called through `super()` shall run with the class of the instance as `cls` also when a class derived from the class of the enclosing method defines the class method again.
    pub const CLS_46: Self = Self("CLS-46");
    /// An enum class with a member annotated, assigned with several targets or a tuple of names, or of `auto(value)`, an `IntEnum` member of a `str` `int()` reads, `_ignore_` and `_order_`, a flag member of several bits or of `0`, a class derived from `str` or `int` and `Enum`, `@unique`, `_missing_`, and a class derived from an enum class without members that is no flag shall be accepted as CPython gives it, and a `_sunder_` member name refused with CPython's error.
    pub const CLS_47: Self = Self("CLS-47");
    /// A class shall be accepted with `dict[K, V]` or `list[T]` as its base, its instances dicts or lists with the base's methods, held where the base is declared unless the class defines a method of the base again (CLS-49); it shall define `__missing__`, `__init__` and methods of its own (ADR-0145).
    pub const CLS_48: Self = Self("CLS-48");
    /// A class derived from `dict` or `list` shall define the methods and operators of its base again, but `__getitem__`, `__setitem__`, `__iter__`, `__len__`, `__contains__`, `__bool__`, and `__eq__` without `__ne__`, which shall be refused; an instance of a class that defines one again shall be held as its class, `Any`, `object` and an iterable, a collection, a container or a reversible, and refused where its base or another abstract collection is declared (ADR-0145).
    pub const CLS_49: Self = Self("CLS-49");
    /// A class shall define `__float__`, `__int__`, `__round__`, `__floor__`, `__ceil__`, `__trunc__`, `__divmod__`, `__rdivmod__` and `__format__`, which `float()`, `int()`, `round()`, `math.floor`, `math.ceil`, `math.trunc`, `divmod()` and formatting call as CPython calls them, also for a value held as `Any` but in `math`, which takes no `Any` value (ADR-0146).
    pub const CLS_50: Self = Self("CLS-50");
    /// A class shall define `__fspath__`, returning a `str` or a `bytes`, which `os.fspath`, the functions of `os.path` and `open` call as CPython does, and an instance of it shall be held where `os.PathLike` is declared; `open` shall take a `bytes` path too, read as `os.fsdecode` reads it (ADR-0149).
    pub const CLS_53: Self = Self("CLS-53");
    /// A class body shall accept the statements CPython runs there: assignments to several names or by unpacking, `if`, `for`, `while`, `try` and expression statements, each name they bind becoming a class variable.
    pub const CLS_54: Self = Self("CLS-54");
    /// A class defined inside a function, a class or a block shall be accepted, a new class object made each time its `class` statement runs, as in CPython.
    pub const CLS_55: Self = Self("CLS-55");
    /// `__del__` shall be called when an instance's last reference goes, and by the cycle collector for an instance in a cycle, as CPython calls it.
    pub const CLS_56: Self = Self("CLS-56");
    /// `__call__`, `__index__`, `__reversed__`, `__bytes__`, `__complex__`, `__length_hint__`, `__init_subclass__`, `__set_name__` and `__class_getitem__` shall be accepted and called where CPython calls them.
    pub const CLS_57: Self = Self("CLS-57");
    /// A class derived from `dict` or `list` shall define `__eq__` without `__ne__`, and `__bool__`, `__iter__`, `__len__`, `__contains__`, `__getitem__` and `__setitem__` again, each called where CPython calls it (CLS-49).
    pub const CLS_58: Self = Self("CLS-58");
    /// A class with several bases shall be accepted, with CPython's method resolution order, `super()` following it, and instances laid out so the methods of each base read their attributes.
    pub const CLS_59: Self = Self("CLS-59");
    /// `__get__`, `__set__` and `__delete__` of the class of a class attribute shall be called when an instance or the class reads, assigns or deletes the attribute, as CPython calls a descriptor's methods.
    pub const CLS_60: Self = Self("CLS-60");
    /// `__getattr__`, `__getattribute__`, `__setattr__` and `__delattr__` shall be called where CPython calls them (OI-56).
    pub const CLS_61: Self = Self("CLS-61");
    /// An attribute shall be added to, replaced on or deleted from an instance, a class, a module or a function when the program runs, by assignment, `setattr` or `delattr`, as in CPython, in place of the rejection CLS-02 gives up to then (OI-56).
    pub const CLS_62: Self = Self("CLS-62");
    /// A metaclass, the keywords of a class statement, a class decorator that returns another object than the class it is given, and `type()` with three arguments shall be accepted, each class made as CPython makes it (OI-34).
    pub const CLS_63: Self = Self("CLS-63");
    /// An enum class with members of other values than constants, such as a `float` or a computed value, with `__init__`, `__new__` or `_generate_next_value_`, with members named `name` or `value`, with other decorators than `@unique` or with type parameters, derived from `ReprEnum`, with the `boundary` keyword, with other bases than one `str` or `int` mixin, or derived from a flag without members, and the names `member`, `nonmember` and `verify` of `enum`, shall be accepted as CPython gives them.
    pub const CLS_64: Self = Self("CLS-64");
    /// Every other method whose name begins and ends with two underscores shall be accepted, and called where CPython calls it, such as `__post_init__` of a dataclass, `__replace__`, `__sizeof__`, `__dir__`, `__getstate__`, `__setstate__` and `__reduce__`.
    pub const CLS_65: Self = Self("CLS-65");
    /// `for` shall iterate over `range`, `str`, `bytes`, `list`, `tuple`, `dict`, `set` and any class with `__iter__` and `__next__`.
    pub const CST_03: Self = Self("CST-03");
    /// `try` with `except`, `else` and `finally` clauses shall be accepted, and `finally` shall run on `return`, `break`, `continue` and exceptions.
    pub const CST_04: Self = Self("CST-04");
    /// `with` shall call `__enter__` and `__exit__` as the Language Reference defines, also when the block exits early.
    pub const CST_05: Self = Self("CST-05");
    /// `match` shall be accepted with literal, capture, wildcard, value, sequence, mapping and class patterns, guards and `\\|` alternatives.
    pub const CST_06: Self = Self("CST-06");
    /// A `match` whose cases without a guard leave a member of the subject's union, optional or `bool` type unmatched shall report a warning that names the members (ADR-0033).
    pub const CST_07: Self = Self("CST-07");
    /// `for` shall iterate over any class with `__iter__` and `__next__`, and end when `__next__` raises `StopIteration` (OI-17).
    pub const CST_08: Self = Self("CST-08");
    /// `iter` and `next`, with and without a default, shall be available for the built-in iterables.
    pub const CST_09: Self = Self("CST-09");
    /// The parameters of `__exit__` after `self` may be left without annotations, and shall then have the types `type[BaseException] \| None`, `BaseException \| None` and `TracebackType \| None`; the traceback shall be one object of type `traceback`, written as CPython writes one, which holds no frames.
    pub const CST_10: Self = Self("CST-10");
    /// A class with `__getitem__` and no `__iter__` shall be iterable through `__getitem__` with the positions 0, 1, 2 and so on until it raises `IndexError`, in `for`, `in` and every builtin that iterates, as CPython's sequence protocol does.
    pub const CST_11: Self = Self("CST-11");
    /// `bool` shall have the values `True` and `False`, and `&`, `|`, `^` and `not` shall be accepted on them.
    pub const DAT_03: Self = Self("DAT-03");
    /// `str` shall be an immutable sequence of Unicode code points. `len()` and indexing shall count code points, and indexing shall return a `str` of length 1.
    pub const DAT_05: Self = Self("DAT-05");
    /// `bytes` shall be an immutable sequence of integers from 0 to 255.
    pub const DAT_06: Self = Self("DAT-06");
    /// `list[T]` shall be a mutable sequence.
    pub const DAT_07: Self = Self("DAT-07");
    /// `tuple[...]` shall be an immutable sequence with a fixed number of items, each with its own type.
    pub const DAT_08: Self = Self("DAT-08");
    /// `dict[K, V]` shall be a mutable mapping that iterates in insertion order.
    pub const DAT_09: Self = Self("DAT-09");
    /// `set[T]` shall be a mutable set.
    pub const DAT_10: Self = Self("DAT-10");
    /// Slicing shall return a new object with the items selected by start, stop and step, as in Python.
    pub const DAT_12: Self = Self("DAT-12");
    /// Assigning to a slice of a list shall replace the selected items with the items of a list, as in Python.
    pub const DAT_13: Self = Self("DAT-13");
    /// `tuple[T, ...]` shall be an immutable sequence of any number of items of type `T`, and a tuple of a fixed number of items of type `T` shall be accepted where one is expected.
    pub const DAT_14: Self = Self("DAT-14");
    /// The methods of `set` that combine a set with others, `union`, `intersection`, `difference`, `symmetric_difference`, `update`, `intersection_update`, `difference_update`, `symmetric_difference_update`, `issubset`, `issuperset` and `isdisjoint`, shall accept any iterable of the set's item type, and as many arguments as CPython accepts, with CPython's results and order.
    pub const DAT_15: Self = Self("DAT-15");
    /// `reversed` of a dict and of its views, `dict` with keyword arguments, `dict.fromkeys`, and the comparisons and set operations of `dict.keys()` and `dict.items()` shall be available with Python's results.
    pub const DAT_16: Self = Self("DAT-16");
    /// `range` shall be a value as well as a loop source: a sequence of `int` with `len`, indexing, slicing, `in`, `==` and `repr`, as in Python.
    pub const DAT_17: Self = Self("DAT-17");
    /// `frozendict` (PEP 814) shall be an immutable, hashable mapping with CPython's methods, `|` and text, under a Python floor of 3.15 or later.
    pub const DAT_18: Self = Self("DAT-18");
    /// Arithmetic on `bool` operands, and `abs`, `round` and `sum` of them, shall give CPython's results, a `bool` taken as the `int` 0 or 1, such as `True + 1 == 2` and `-True == -1`; `~` of a `bool`, which CPython deprecates since 3.12, shall be rejected (ADR-0098).
    pub const DAT_19: Self = Self("DAT-19");
    /// Where CPython 3.12 to 3.15 give a `SyntaxWarning` while compiling a program TyPy accepts, TyPy shall give a warning: for an invalid escape sequence and for an assertion that is always true.
    pub const DIA_08: Self = Self("DIA-08");
    /// Raising and catching exceptions shall follow the Language Reference, including matching on base classes.
    pub const EXC_01: Self = Self("EXC-01");
    /// An exception shall not cross a function exported to C (FFI-05): a `SystemExit` shall end the process with its status, and any other exception shall abort it with the exception printed.
    pub const EXC_05: Self = Self("EXC-05");
    /// A `return`, `break` or `continue` that leaves a `finally` block shall be rejected, as PEP 765 makes CPython 3.14 warn about it (ADR-0013).
    pub const EXC_06: Self = Self("EXC-06");
    /// A `raise` without an expression shall re-raise the exception being handled, and shall be rejected outside an `except` clause.
    pub const EXC_07: Self = Self("EXC-07");
    /// An `except` clause shall name one exception class or a tuple of them, with or without `as`, or none for a bare `except`; any other expression shall be rejected.
    pub const EXC_09: Self = Self("EXC-09");
    /// Calling `UnicodeDecodeError` or `UnicodeEncodeError`, or deriving a class from them, shall be rejected; catching them shall be accepted.
    pub const EXC_12: Self = Self("EXC-12");
    /// `OSError` and its subclasses built with two to five arguments shall give the subclass for the `errno`, and the attributes `errno`, `strerror` and `filename`, as CPython does.
    pub const EXC_14: Self = Self("EXC-14");
    /// `args` of an exception and `code` of a `SystemExit` shall be values of their own: stored, passed, indexed and iterated.
    pub const EXC_15: Self = Self("EXC-15");
    /// An `OSError` shall take arguments of any type, more than five of them, and two or more through `super().__init__`, as CPython does.
    pub const EXC_16: Self = Self("EXC-16");
    /// `args` of an exception shall hold the `args` of an exception of a related class, a type that nests without end, as CPython allows.
    pub const EXC_17: Self = Self("EXC-17");
    /// `characters_written` of a `BlockingIOError`, and a number as the third argument of `OSError` or `BlockingIOError`, shall behave as CPython's do.
    pub const EXC_18: Self = Self("EXC-18");
    /// The special methods an exception class of the program defines, such as `__eq__`, `__lt__`, `__hash__` and `__len__`, shall be called by the operators and the built-in functions as they are for other classes.
    pub const EXC_20: Self = Self("EXC-20");
    /// `ExceptionGroup`, `BaseExceptionGroup` and `except*` clauses shall be accepted, with CPython's matching, splitting and nesting of groups and its report of an uncaught group.
    pub const EXC_21: Self = Self("EXC-21");
    /// `+`, `-`, `*`, `/`, `//`, `%` and `**` shall give Python's results for `int` and `float`, including `/` on two `int` values returning `float` and `%` taking the sign of the divisor.
    pub const EXP_02: Self = Self("EXP-02");
    /// `int ** int` shall be accepted only when the exponent is a non-negative integer literal, because CPython returns `float` for a negative exponent.
    pub const EXP_04: Self = Self("EXP-04");
    /// Comparisons shall be accepted between values of the same type, and between `int` and `float`.
    pub const EXP_06: Self = Self("EXP-06");
    /// `in` and `not in` shall be accepted on `str`, `bytes`, `list`, `tuple`, `dict` and `set`.
    pub const EXP_07: Self = Self("EXP-07");
    /// `is` and `is not` shall be accepted only when one operand is `None` or both operands are class instances.
    pub const EXP_08: Self = Self("EXP-08");
    /// `and` and `or` shall short-circuit and return one of their operands, and shall be accepted only when both operands have the same type.
    pub const EXP_09: Self = Self("EXP-09");
    /// A value shall be accepted in a truth test when its type is `bool`, `int`, `float`, `str`, `bytes`, a built-in container, `T \\| None`, or a class that defines `__bool__` or `__len__`.
    pub const EXP_10: Self = Self("EXP-10");
    /// Conditional expressions `x if c else y` shall be accepted when both branches have the same type.
    pub const EXP_11: Self = Self("EXP-11");
    /// List, dict and set comprehensions shall be accepted, each with its own scope.
    pub const EXP_12: Self = Self("EXP-12");
    /// Assignment expressions `:=` shall be accepted.
    pub const EXP_13: Self = Self("EXP-13");
    /// `lambda` expressions shall be accepted where the expected type is a `Callable`.
    pub const EXP_14: Self = Self("EXP-14");
    /// Generator expressions shall be accepted.
    pub const EXP_15: Self = Self("EXP-15");
    /// Calls with positional, keyword and default arguments shall be accepted, and default values shall be evaluated once, when the function is defined.
    pub const EXP_16: Self = Self("EXP-16");
    /// `*args` and `**kwargs` with annotated element types shall be accepted.
    pub const EXP_17: Self = Self("EXP-17");
    /// An assignment expression inside a generator expression shall bind the variable of the function around it.
    pub const EXP_18: Self = Self("EXP-18");
    /// `*` and `**` shall be accepted in a call of a built-in function or method other than `print`, of a function value and of an exception class, and `**` in a call of `print`, binding as CPython binds them (ADR-0073).
    pub const EXP_19: Self = Self("EXP-19");
    /// A default value other than a constant, such as `-1`, a tuple or a call, shall be accepted and evaluated once, when the function is defined.
    pub const EXP_20: Self = Self("EXP-20");
    /// `**` shall be accepted in a call of a function value, binding the keywords by the names of the function the value holds, as CPython binds them.
    pub const EXP_21: Self = Self("EXP-21");
    /// `*` of any iterable and `**` of any `dict[str, V]` shall be accepted in a call of a built-in function or method other than `print`, of a method through a protocol value and of an exception class, `*` in a call of a function value, and `**` in a call of `print`.
    pub const EXP_22: Self = Self("EXP-22");
    /// A list, set or generator comprehension whose element is `*iterable`, and a dict comprehension whose element is `**mapping` (PEP 798), shall unpack each into the result, under a Python floor of 3.15 or later.
    pub const EXP_23: Self = Self("EXP-23");
    /// `**` of any `dict[str, V]` shall be accepted in a call of a built-in function or method other than `print` and of a function of a built-in module, each key binding the keyword it names when the program runs, with CPython's error for a value its parameter does not take (ADR-0099).
    pub const EXP_24: Self = Self("EXP-24");
    /// The `@` and `@=` operators shall call `__matmul__`, `__rmatmul__` and `__imatmul__` of a class that defines them, as the other binary operators call theirs (CLS-07).
    pub const EXP_25: Self = Self("EXP-25");
    /// `...` shall be a value, the one `Ellipsis` object, with CPython's type and `repr`.
    pub const EXP_26: Self = Self("EXP-26");
    /// `int ** int` of any exponent, typed `int | float` (0.14).
    pub const EXP_27: Self = Self("EXP-27");
    /// A module-level `ctypes.CDLL` or `ctypes.cdll.LoadLibrary` call with a string literal shall link the named library.
    pub const FFI_01: Self = Self("FFI-01");
    /// A C function shall be callable when its `argtypes` and `restype` are assigned at module level, with ctypes types, before its first call. A call to a function without both shall be rejected.
    pub const FFI_02: Self = Self("FFI-02");
    /// The ctypes types `c_int8` to `c_uint64`, `c_int`, `c_long`, `c_size_t`, `c_ssize_t`, `c_float`, `c_double`, `c_bool`, `c_char_p`, `c_void_p`, `POINTER(T)` and `Structure` subclasses with a literal `_fields_` list shall be accepted, with the conversions and the wrap-around that ctypes defines.
    pub const FFI_03: Self = Self("FFI-03");
    /// Whether a library is linked statically or dynamically shall be set in `typy.toml`, not in the source.
    pub const FFI_04: Self = Self("FFI-04");
    /// A function that `__all__` of a module built with `--lib` lists shall be exported with an unmangled C symbol and the C types its annotations give, and the build shall write a matching C header (ADR-0032).
    pub const FFI_05: Self = Self("FFI-05");
    /// `ctypes.CFUNCTYPE` callbacks shall be accepted.
    pub const FFI_06: Self = Self("FFI-06");
    /// A C header shall be convertible into a module of ctypes declarations.
    pub const FFI_07: Self = Self("FFI-07");
    /// A library a `ctypes` declaration loads, and its functions, shall be values a program stores, passes and prints.
    pub const FFI_09: Self = Self("FFI-09");
    /// The ctypes names `c_char`, `c_wchar`, `c_wchar_p`, `create_string_buffer`, `cast` and `addressof`, pointers to and arrays of pointers and arrays, arrays whose length is not an integer literal, array slices, `byref` other than as a C function's argument, assigning a pointer's `contents`, ctypes classes as values, in annotations, `isinstance` and `type`, and `POINTER`, `pointer`, `byref`, `sizeof`, `CDLL` and `cdll` as values shall be accepted.
    pub const FFI_10: Self = Self("FFI-10");
    /// Methods and class attributes other than one `_fields_` list in a `Structure` subclass, `_fields_` assigned after the class statement, bit fields, a subclass of a `Structure` subclass, and `ctypes.Union` shall be accepted.
    pub const FFI_11: Self = Self("FFI-11");
    /// The other names of `ctypes`, such as `memmove`, `memset`, `string_at`, `wstring_at`, `create_unicode_buffer`, `resize`, `alignment`, `get_errno`, `set_errno`, `c_longdouble`, `LittleEndianStructure` and `BigEndianStructure`, the module `ctypes.util`, assigning a slice of an array, `ctypes.Structure` and `ctypes.Union` as values, the field descriptors of a structure class such as `Point.y.offset`, and, in a structure class, decorators, keywords and type parameters of the class, special methods other than `__init__`, `__repr__` and `__str__`, a member a derived class or the class itself defines again, decorators on a method other than `staticmethod`, `classmethod` and `property`, a method held as a value and `super()` other than for `__init__` and a base's method shall be accepted; `pydll`, `PyDLL`, `pythonapi`, `py_object` and `PYFUNCTYPE`, which reach CPython's C API, shall be rejected.
    pub const FFI_16: Self = Self("FFI-16");
    /// Module-level function definitions shall be accepted.
    pub const FUN_01: Self = Self("FUN-01");
    /// Keyword-only and positional-only parameters shall be accepted.
    pub const FUN_03: Self = Self("FUN-03");
    /// Nested functions and closures shall be accepted, capturing variables as Python does.
    pub const FUN_04: Self = Self("FUN-04");
    /// A function, nested function, `lambda` or method the program defines shall be a value of type `Callable[[A, ...], R]`.
    pub const FUN_05: Self = Self("FUN-05");
    /// User-defined decorators whose types can be checked shall be accepted.
    pub const FUN_06: Self = Self("FUN-06");
    /// A generator function shall be annotated to return `Generator[Y, S, R]`, `Iterator[Y]`
    /// or `Iterable[Y]`, and its call shall give a generator object of that type.
    pub const FUN_07: Self = Self("FUN-07");
    /// A built-in function or a method of a built-in type shall be a value where a `Callable` is expected.
    pub const FUN_08: Self = Self("FUN-08");
    /// A class method, a static method a subclass defines again, a protocol value's method and
    /// an override held otherwise than its base shall be values when read through an instance.
    pub const FUN_09: Self = Self("FUN-09");
    /// A nested function inside a generic function, and one with type parameters of its own,
    /// shall be accepted.
    pub const FUN_10: Self = Self("FUN-10");
    /// A `yield` or `yield from` inside a larger expression shall be accepted.
    pub const FUN_12: Self = Self("FUN-12");
    /// A function, nested function, method or `lambda` with `*args` or `**kwargs` parameters shall be a value where a `Callable` is expected, taking the arguments the `Callable` passes.
    pub const FUN_13: Self = Self("FUN-13");
    /// User-defined decorators shall be accepted on methods, alone and together with `@staticmethod`, `@classmethod` and `@property`.
    pub const FUN_15: Self = Self("FUN-15");
    /// A class of the program or an exception class shall be a value where a `Callable` is expected, its `__init__` taking the arguments the `Callable` passes.
    pub const FUN_16: Self = Self("FUN-16");
    /// `property`, `staticmethod` and `classmethod`, and the objects they make, such as a property read through its class, shall be values as CPython's are.
    pub const FUN_17: Self = Self("FUN-17");
    /// A nested function with type parameters of its own shall be accepted, with a copy for each set of types its calls give.
    pub const FUN_18: Self = Self("FUN-18");
    /// A nested function, a method or a `lambda` with `*args` or `**kwargs` parameters, or with parameters that have defaults, shall be a value where a `Callable` its parameters fit is expected.
    pub const FUN_19: Self = Self("FUN-19");
    /// A function defined inside an `if`, `for`, `while`, `try` or `with` block of a module shall be accepted, its name bound when its `def` statement runs.
    pub const FUN_20: Self = Self("FUN-20");
    /// `async def`, `await`, `async for`, `async with`, asynchronous generators and asynchronous comprehensions shall be accepted, with an `asyncio` that gives its event loop, tasks, `gather`, `sleep`, queues and locks.
    pub const FUN_21: Self = Self("FUN-21");
    /// Generic functions and classes shall be written with PEP 695 type parameter lists; `TypeVar` and `Generic` shall be rejected until GEN-21 accepts them in 0.14.
    pub const GEN_01: Self = Self("GEN-01");
    /// Type parameters with a bound or with constraints shall be accepted and checked.
    pub const GEN_02: Self = Self("GEN-02");
    /// Generics shall compile to one copy per concrete type, with no run-time type information.
    pub const GEN_03: Self = Self("GEN-03");
    /// Classes derived from `typing.Protocol` shall be satisfied by any class with matching methods, checked when the program is compiled.
    pub const GEN_04: Self = Self("GEN-04");
    /// `isinstance` with a protocol shall be rejected.
    pub const GEN_05: Self = Self("GEN-05");
    /// `*Ts` and `**P` type parameters, and defaults of type parameters, shall be accepted.
    pub const GEN_06: Self = Self("GEN-06");
    /// A generic function or class of another module shall be usable, made from its source as ADR-0016's interfaces carry it.
    pub const GEN_07: Self = Self("GEN-07");
    /// A generic class shall be accepted with a base other than `object`, as the base of another class, and with class variables and defaults.
    pub const GEN_08: Self = Self("GEN-08");
    /// Type parameters shall be accepted on a method of a generic class, a special method, a property, a class method, and a method that overrides or is overridden.
    pub const GEN_09: Self = Self("GEN-09");
    /// A protocol shall be usable as the type of a variable, an attribute, a result and a container item outside a parameter, and of a parameter of a special method or a property.
    pub const GEN_10: Self = Self("GEN-10");
    /// A class variable or an attribute default of a generic class whose annotation names a type parameter of the class shall be accepted.
    pub const GEN_11: Self = Self("GEN-11");
    /// A generic class shall be accepted with an exception class as its base.
    pub const GEN_12: Self = Self("GEN-12");
    /// A generic protocol shall be accepted, satisfied by the classes whose members fit it for its type arguments.
    pub const GEN_13: Self = Self("GEN-13");
    /// `isinstance` and a class pattern with a generic class shall narrow a variable of a base's type to the copies of the class the program makes.
    pub const GEN_14: Self = Self("GEN-14");
    /// A class derived from a copy of a generic class shall inherit the generic class's class methods, and a dataclass derived from a copy of a generic dataclass its fields.
    pub const GEN_15: Self = Self("GEN-15");
    /// Type parameters shall be accepted on a special method, on a property, and on a method that overrides or is overridden by one with other type parameters or in a generic class, and a class method with type parameters shall be callable through an instance.
    pub const GEN_16: Self = Self("GEN-16");
    /// A protocol shall be usable as the base of a class, with properties, static methods, class methods, class variables and defaults, and in the signatures of its own methods; an attribute shall be assignable through a protocol value, and a value of a built-in type shall be held as a protocol.
    pub const GEN_17: Self = Self("GEN-17");
    /// A comparison of values whose type holds a type parameter without a bound shall be accepted in a generic function and checked in each copy the program makes of it (ADR-0120).
    pub const GEN_18: Self = Self("GEN-18");
    /// `args` and `kwargs` of `*args: P.args, **kwargs: P.kwargs` shall be values as well as passed on: a tuple of the arguments the caller gave by position and a dict of those it gave by name, as CPython makes them.
    pub const GEN_20: Self = Self("GEN-20");
    /// Generics written with `TypeVar` and `Generic` (0.14).
    pub const GEN_21: Self = Self("GEN-21");
    /// Source files shall be UTF-8 with the `.py` extension.
    pub const LEX_01: Self = Self("LEX-01");
    /// Bytes literals shall be accepted.
    pub const LEX_06: Self = Self("LEX-06");
    /// f-strings, with conversions and format specifications, shall be accepted.
    pub const LEX_07: Self = Self("LEX-07");
    /// Imaginary literals shall be rejected.
    pub const LEX_08: Self = Self("LEX-08");
    /// A source file larger than 16 MiB shall be rejected with a diagnostic before it is parsed, so input size cannot exhaust the compiler's memory.
    pub const LEX_09: Self = Self("LEX-09");
    /// A `\u` or `\U` escape of a surrogate code point, U+D800 to U+DFFF, in a `str` literal shall give that code point, as CPython keeps it.
    pub const LEX_10: Self = Self("LEX-10");
    /// Brackets nested more than 200 deep and blocks nested more than 99 deep shall be rejected with CPython's messages, and expressions and statements nested more than 25000 deep shall be rejected, so that no program nests past what the compiler's stack holds.
    pub const LEX_11: Self = Self("LEX-11");
    /// A template string (PEP 750) shall evaluate to a `string.templatelib.Template` whose `strings`, `interpolations` and `values`, iteration and `+` are CPython's, under a Python floor of 3.14 or later.
    pub const LEX_12: Self = Self("LEX-12");
    /// An imaginary literal shall be a `complex` value, and `complex` shall be accepted with CPython's arithmetic, comparisons, `abs`, `repr`, `complex()` and the `cmath` module, in place of the rejection LEX-08 gives up to then.
    pub const LEX_13: Self = Self("LEX-13");
    /// `print` with `sep` and `end`, `len`, `range`, `abs`, `min`, `max`, `int`, `float`, `str`, `bool`, `repr`, `ord` and `chr` shall be available.
    pub const LIB_01: Self = Self("LIB-01");
    /// `list`, `dict`, `set`, `tuple`, `sorted`, `reversed`, `enumerate`, `zip`, `sum`, `any`, `all` and `round` shall be available.
    pub const LIB_02: Self = Self("LIB-02");
    /// The methods of `str`, `bytes`, `list`, `dict` and `set` listed in the design shall be available with Python's results.
    pub const LIB_03: Self = Self("LIB-03");
    /// `sys.argv`, `sys.exit`, `sys.stdout`, `sys.stderr`, the `file` argument of `print`, `input` and `open` for text files shall be available.
    pub const LIB_04: Self = Self("LIB-04");
    /// The `math` module shall be available.
    pub const LIB_05: Self = Self("LIB-05");
    /// The `dataclasses` names in CLS-05 and the `typing` names in TYP and GEN shall be available.
    pub const LIB_06: Self = Self("LIB-06");
    /// `os.environ` and the names of `os` that LIB-42 does not give shall be available; `os.path` comes with LIB-35.
    pub const LIB_07: Self = Self("LIB-07");
    /// Importing a standard library module that TyPy does not provide shall be rejected with the list of modules it provides.
    pub const LIB_08: Self = Self("LIB-08");
    /// `str % values`, printf-style formatting with a value, a tuple of values or a dict of named values, shall be accepted with Python's results.
    pub const LIB_10: Self = Self("LIB-10");
    /// `format % values` shall be accepted with a format that is not a string literal, and with a `tuple[T, ...]` of values.
    pub const LIB_11: Self = Self("LIB-11");
    /// `math.fsum`, `math.prod`, `math.sumprod`, `math.dist`, `math.gamma` and `math.lgamma` shall be available.
    pub const LIB_12: Self = Self("LIB-12");
    /// `sys.maxsize`, `sys.byteorder`, `sys.platform`, `sys.version`, `sys.version_info`, `sys.hexversion`, `sys.maxunicode`, `sys.getrecursionlimit`, `sys.setrecursionlimit` and `sys.stdin` shall be available.
    pub const LIB_13: Self = Self("LIB-13");
    /// `open` shall accept binary modes, `+` modes, a mode that is not a literal, encodings other than UTF-8 and the arguments `buffering`, `errors`, `newline`, `closefd` and `opener`; a text file shall have `seek`, `tell`, `truncate`, `fileno`, `isatty`, `readable`, `writable` and `seekable`, and the attributes `name`, `mode` and `closed`; closing `sys.stdout` or `sys.stderr` shall close it.
    pub const LIB_14: Self = Self("LIB-14");
    /// `math.fsum`, `math.dist`, `math.prod` and `math.sumprod` shall take items of a union of number types, and `math.prod` a `bool` start.
    pub const LIB_15: Self = Self("LIB-15");
    /// `sys.version_info` shall be a value as CPython's: printed, stored, passed and imported with `from sys import version_info`.
    pub const LIB_16: Self = Self("LIB-16");
    /// The names `Optional`, `Union`, `List`, `Dict`, `Set`, `Tuple` and `Type` of `typing` shall be accepted in annotations as the types they spell; `Callable` follows function values (FUN-05).
    pub const LIB_17: Self = Self("LIB-17");
    /// The `opener` argument of `open` shall be accepted.
    pub const LIB_18: Self = Self("LIB-18");
    /// `open` with a binary mode shall accept a `buffering` that is not a literal, as `typing.BinaryIO`.
    pub const LIB_19: Self = Self("LIB-19");
    /// The abstract collections of `collections.abc` and `typing`, such as `Sequence`, `Mapping`, `MutableSequence` and `Collection`, shall be accepted as types, and a value of type `Iterable[T]` shall be testable against `Iterator`.
    pub const LIB_20: Self = Self("LIB-20");
    /// `math.prod` shall take items and a start other than numbers, multiplying them in turn as CPython does.
    pub const LIB_21: Self = Self("LIB-21");
    /// `map`, `filter` and `callable` shall be available, `map` and `filter` giving iterators that go on after the function raises, as CPython's do.
    pub const LIB_23: Self = Self("LIB-23");
    /// `Sized`, `Hashable` and `MappingView` shall be accepted as types, and a class of the program with the methods of `Collection`, `Container` or `Reversible` shall be accepted where that collection is expected.
    pub const LIB_24: Self = Self("LIB-24");
    /// `map` and `filter` themselves shall be values, held in a variable, passed, written and given to `isinstance`, and `map` shall take `*` arguments, as CPython's classes are and do.
    pub const LIB_25: Self = Self("LIB-25");
    /// `math.integer` (PEP 791) shall be available with `comb`, `factorial`, `gcd`, `isqrt`, `lcm` and `perm`, under a Python floor of 3.15 or later.
    pub const LIB_26: Self = Self("LIB-26");
    /// `textwrap`, `base64` with the `binascii` functions it uses, `heapq`, `bisect` and `string` shall be available, written in typed Python that CPython also runs, with signatures a test compares with typeshed's (ADR-0007, ADR-0097, ADR-0119, ADR-0121).
    pub const LIB_27: Self = Self("LIB-27");
    /// The builtins `divmod`, `bin`, `hex`, `oct`, `pow`, `format` and `bytearray` shall be available, as CPython gives them.
    pub const LIB_28: Self = Self("LIB-28");
    /// `from __future__ import annotations` shall be accepted, and shall change nothing TyPy compiles.
    pub const LIB_29: Self = Self("LIB-29");
    /// `statistics`, `time` and `random` shall be available, written in typed Python that CPython also runs, with the operating system reached through the private module `_typy` and signatures a test compares with typeshed's (ADR-0007, ADR-0119).
    pub const LIB_30: Self = Self("LIB-30");
    /// A standard library module written in typed Python shall give the functions, classes, methods and parameters Python 3.13 and 3.14 add to it, such as `base64.z85encode` from 3.13 and `heapq.heapify_max` from 3.14, and a program shall read each only under that Python floor or a later one, as LIB-05 does for `math`; the methods of `pathlib` that LIB-43 gives, `PurePath.parser` (MOD-19) and `copy.replace` (LIB-51) come with those requirements.
    pub const LIB_32: Self = Self("LIB-32");
    /// `copy.copy` and `copy.deepcopy` shall be available for a value of any type, with the `memo` of `deepcopy` and a class's own `__copy__` and `__deepcopy__`, given by the compiler since they read each object's class (ADR-0121).
    pub const LIB_33: Self = Self("LIB-33");
    /// `hash` shall be available for a value of every type that has a hash, giving the hash a set or a dict keeps it by, CPython's for an `int`, a `float`, a `bool`, `None` and tuples of them and what `__hash__` returns for an instance, and shall refuse a value of a type that has none (ADR-0122).
    pub const LIB_34: Self = Self("LIB-34");
    /// `itertools`, `collections`, `datetime`, `pathlib`, `os.path`, `fractions` and `re` shall be available, written in typed Python that CPython also runs, reaching the operating system through the private module `_typy` where they need it, with signatures a test compares with typeshed's (ADR-0119).
    pub const LIB_35: Self = Self("LIB-35");
    /// `json`, `functools`, `argparse`, `logging` and `csv` shall be available, written in typed Python that CPython also runs, with signatures a test compares with typeshed's (ADR-0119).
    pub const LIB_36: Self = Self("LIB-36");
    /// `tuple.count`, `tuple.index`, `int.bit_length`, `int.bit_count`, `int.to_bytes`, `int.from_bytes`, `int.as_integer_ratio`, `float.as_integer_ratio` and `float.is_integer` shall be available with CPython's results and errors.
    pub const LIB_37: Self = Self("LIB-37");
    /// `warnings.warn` shall be available with the warning categories, writing CPython's text of a warning, `file:line: Category: message` and the source line, to standard error once for each place under the default filter, and a standard library module TyPy writes in Python shall warn where CPython's does.
    pub const LIB_38: Self = Self("LIB-38");
    /// `start`, `stop` and `step` of a range, and its `index` and `count` of an `int`, shall be available with CPython's results and errors.
    pub const LIB_40: Self = Self("LIB-40");
    /// `collections.ChainMap`, `UserDict`, `UserList`, `UserString` and `namedtuple` shall be available, the first four derived from the abstract collections of `collections.abc` (CLS-37), and `deque` shall be a `MutableSequence`, as CPython registers it.
    pub const LIB_41: Self = Self("LIB-41");
    /// `import os` shall give `os.path`, `os.fspath`, `os.PathLike` and the constants `sep`, `altsep`, `extsep`, `pathsep`, `curdir`, `pardir`, `defpath`, `devnull` and `linesep`, and refuse every other name of `os` with E0201 as planned for 1.0 (LIB-07) (ADR-0149).
    pub const LIB_42: Self = Self("LIB-42");
    /// `pathlib` shall give `PureWindowsPath` and `WindowsPath`, `Path.open`, `stat` and `lstat`, `chmod` and `lchmod`, `owner` and `group`, `symlink_to` and `hardlink_to`, `copy`, `copy_into`, `move` and `move_into`, `info`, `as_uri` and `from_uri`, and `parents` as a sequence of its own, as CPython 3.15 does.
    pub const LIB_43: Self = Self("LIB-43");
    /// `enumerate`, `zip` and `reversed` objects shall be values a program stores, passes and steps with `next`, of CPython's types, as well as in a loop, a comprehension or an argument.
    pub const LIB_45: Self = Self("LIB-45");
    /// `threading`, `queue` and `concurrent.futures` shall run threads in parallel over shared objects, with biased reference counts (MEM-12, ADR-0096).
    pub const LIB_46: Self = Self("LIB-46");
    /// `doctest` shall run the examples of a module's docstrings as CPython runs them (OI-43, OI-54).
    pub const LIB_48: Self = Self("LIB-48");
    /// `unittest` shall find and run a module's test cases, their test methods and their results as CPython's `unittest` does.
    pub const LIB_49: Self = Self("LIB-49");
    /// A `stacklevel` of `warnings.warn` of 3 or more, or computed when the program runs, its `skip_file_prefixes`, a call of it with `stacklevel=2` inside a `lambda`, and a function that warns for its caller read as a value shall be accepted, naming the place CPython names, and `re` shall give the `FutureWarning` CPython gives for a doubtful set in a pattern, such as `[[a]`, at the program's call.
    pub const LIB_50: Self = Self("LIB-50");
    /// A standard library module written in typed Python shall give the names and parameters Python 3.15 adds to it, such as `padded` and `wrapcol` of `base64.b64encode`, the alphabets and the base 32 and base 85 functions of `binascii`, `re.prefixmatch` and `^` of `collections.Counter`, and shall give `warnings.deprecated` of Python 3.13, which is a class with `__call__` (CLS-57), and `copy.replace` of Python 3.13, with the `__replace__` of dataclasses, named tuples and the classes of `datetime`.
    pub const LIB_51: Self = Self("LIB-51");
    /// Codecs and error handlers held in variables (1.0).
    pub const LIB_52: Self = Self("LIB-52");
    /// `weakref.ref` shall be available.
    pub const MEM_07: Self = Self("MEM-07");
    /// The allocator shall be replaceable per project through three C functions, allocate, reallocate and free, that `typy.toml` names.
    pub const MEM_08: Self = Self("MEM-08");
    /// A program shall be built from several `.py` files, found from the main file's directory and from paths set in `typy.toml`.
    pub const MOD_01: Self = Self("MOD-01");
    /// Packages with `__init__.py` and relative imports shall be accepted.
    pub const MOD_02: Self = Self("MOD-02");
    /// A circular import shall be rejected with the cycle shown.
    pub const MOD_05: Self = Self("MOD-05");
    /// `lazy import` and `lazy from ... import` are accepted at module level when the Python floor is 3.15 or later.
    pub const MOD_06: Self = Self("MOD-06");
    /// `sys.set_lazy_imports`, `sys.set_lazy_imports_filter` and `sys.lazy_modules` shall be rejected, because they change import behaviour from outside the importing module.
    pub const MOD_09: Self = Self("MOD-09");
    /// A name bound by a lazy import shall be usable from another module, assignable through a lazily imported module, and bindable by more than one lazy import.
    pub const MOD_11: Self = Self("MOD-11");
    /// A function or a class shall be bindable by more than one import of a module, eager or lazy, and by an import inside a block, a call running the one the import that ran last bound, and raising `NameError` when none has run.
    pub const MOD_12: Self = Self("MOD-12");
    /// A module shall be importable inside a function of a module that it imports at module level.
    pub const MOD_13: Self = Self("MOD-13");
    /// A name that imports bind to more than one function or class shall be usable as a value, in an annotation and from another module.
    pub const MOD_14: Self = Self("MOD-14");
    /// An `__init__` shall be able to import a module that imports its own module at module level.
    pub const MOD_15: Self = Self("MOD-15");
    /// `from module import *` shall bind the names the module's `__all__` lists, or else its names that do not start with an underscore, as CPython binds them.
    pub const MOD_17: Self = Self("MOD-17");
    /// A module of the program named like a standard module shall be read where CPython reads it: never for a module every CPython build has before it reads the script's directory, such as `sys`, `os` and `time`; in place of the standard module, also where a standard module imports it, for one CPython writes in Python, such as `random`; and a module that some CPython builds build in, such as `math`, shall be refused with E0202.
    pub const MOD_18: Self = Self("MOD-18");
    /// A module object held other than by a name, such as in a class variable `parser = os.path`, shall give its module-level names as attributes, as MOD-10 gives them through a name, and `pathlib.PurePath.parser`, which Python 3.13 adds, shall be such a module object.
    pub const MOD_19: Self = Self("MOD-19");
    /// The compiler shall not crash on any input; an internal error shall be reported as `E9xxx` with a hint to report it.
    pub const NFR_09: Self = Self("NFR-09");
    /// Assignment, annotated assignment and augmented assignment shall be accepted.
    pub const SMT_01: Self = Self("SMT-01");
    /// Unpacking assignment to several targets shall be accepted for tuples and lists.
    pub const SMT_02: Self = Self("SMT-02");
    /// `assert` shall raise `AssertionError` when its test is false, in every build mode.
    pub const SMT_04: Self = Self("SMT-04");
    /// `del` shall be accepted on list items, list slices and dict keys, and rejected on names and attributes.
    pub const SMT_05: Self = Self("SMT-05");
    /// `raise` shall be accepted with an exception instance or class, with and without `from`.
    pub const SMT_06: Self = Self("SMT-06");
    /// `import` and `from ... import` are accepted for TyPy modules and the supported standard library.
    pub const SMT_07: Self = Self("SMT-07");
    /// `global` shall be accepted for module-level variables.
    pub const SMT_08: Self = Self("SMT-08");
    /// `nonlocal` shall be accepted in nested functions.
    pub const SMT_09: Self = Self("SMT-09");
    /// The `type` statement shall define a type alias, with or without type parameters.
    pub const SMT_10: Self = Self("SMT-10");
    /// `yield` shall be accepted in generator functions.
    pub const SMT_11: Self = Self("SMT-11");
    /// A type alias shall be usable from another module, readable as a value as CPython's `TypeAliasType`, definable inside a function, a class or a block, and given type parameters with a bound or constraints.
    pub const SMT_12: Self = Self("SMT-12");
    /// An augmented assignment to a slice, such as `a[1:3] += [x]`, shall be accepted with CPython's meaning.
    pub const SMT_13: Self = Self("SMT-13");
    /// A `type` alias that names itself, directly or through another alias, such as the type of a JSON value, shall be accepted.
    pub const SMT_14: Self = Self("SMT-14");
    /// `del` of a name (1.0).
    pub const SMT_15: Self = Self("SMT-15");
    /// TyPy shall accept only source that every oracle version, from the program's Python floor up, parses without a syntax error.
    pub const STD_01: Self = Self("STD-01");
    /// STD-02 shall cover only behaviour the Language Reference or the library documentation defines.
    pub const STD_03: Self = Self("STD-03");
    /// TyPy shall reject, with a diagnostic, any program that uses a feature it cannot compile with CPython's meaning.
    pub const STD_04: Self = Self("STD-04");
    /// Every function parameter except `self` and `cls`, and every function return, shall carry a type annotation.
    pub const TYP_01: Self = Self("TYP-01");
    /// Assigning a value of another type to a variable shall be rejected.
    pub const TYP_03: Self = Self("TYP-03");
    /// An empty list, dict or set display shall need an annotation that names its element types.
    pub const TYP_05: Self = Self("TYP-05");
    /// The annotations `list[T]`, `dict[K, V]`, `set[T]`, `tuple[...]` and `T \\| None` shall be accepted.
    pub const TYP_06: Self = Self("TYP-06");
    /// A name annotated `Final` shall not be assigned again.
    pub const TYP_08: Self = Self("TYP-08");
    /// An `int` value shall be rejected where a `float` is declared, because CPython keeps it an `int`: `x: float = 1` prints `1`.
    pub const TYP_09: Self = Self("TYP-09");
    /// `typing.Any`, `typing.cast` and unannotated `object` values shall be rejected.
    pub const TYP_10: Self = Self("TYP-10");
    /// A read of a local variable shall be rejected unless the variable is assigned on every path that reaches the read, so `UnboundLocalError` cannot occur.
    pub const TYP_12: Self = Self("TYP-12");
    /// A local variable or parameter of type `T | None` shall narrow to `T` where an `is None` or `is not None` test, or a truth test that holds, shows it is not `None`, and using it as `T` anywhere else shall be rejected.
    pub const TYP_13: Self = Self("TYP-13");
    /// Annotations that join two or more types other than `None` with `|`, such as `int | str`, shall be accepted, with narrowing by `isinstance` (TYP-07).
    pub const TYP_14: Self = Self("TYP-14");
    /// The annotations `Iterator[T]` and `Iterable[T]`, imported from `collections.abc` or `typing`, shall be accepted for iterators and for the built-in iterables of items of type `T`; their use as values is planned for 0.4 (ADR-0014, ADR-0015).
    pub const TYP_15: Self = Self("TYP-15");
    /// One value assigned to several targets, as in `a = b[0] = value`, shall be converted to each target's type, such as the union an item holds.
    pub const TYP_16: Self = Self("TYP-16");
    /// The names `Iterable` and `Iterator` of `typing` and `collections.abc`, and `List`, `Dict`, `Set`, `Tuple`, `Type`, `Optional[...]` and `Union[...]` of `typing`, shall be accepted as the classes of `isinstance` and of a class pattern, with CPython's answers.
    pub const TYP_17: Self = Self("TYP-17");
    /// The names of `typing` and `collections.abc` shall be values of their own: stored, passed, compared and written as CPython writes them; so shall a type alias that a function or a class defines, an alias given its type arguments, and an alias's `__value__` and `__type_params__`.
    pub const TYP_18: Self = Self("TYP-18");
    /// An operation on a union whose members the runtime cannot tell apart by class or kind, such as two iterators, two file kinds or an iterable, shall be accepted.
    pub const TYP_19: Self = Self("TYP-19");
    /// A typing value shall have the annotations `types.GenericAlias`, `types.UnionType` and `typing.TypeAliasType` where every oracle from the program's floor gives it that class, and shall be callable, testable with `isinstance` when held in a variable, and read through `type()`, `__origin__`, `__args__`, `__name__`, `typing.get_origin` and `typing.get_args` as CPython reads them; so shall the attributes of a type parameter, and an alias a function defines given its type arguments.
    pub const TYP_22: Self = Self("TYP-22");
    /// A parameter, variable, attribute, collection item or result annotated `object` shall hold a value of any type, support `==`, `!=`, `is`, `hash`, `str`, `repr`, truth, `type()` and `isinstance`, and narrow by `isinstance`, a class pattern and `type(x) is C`, as Java narrows `Object` (ADR-0090).
    pub const TYP_23: Self = Self("TYP-23");
    /// `typing.cast(T, value)` shall give `value` as a `T` when it is one, and raise `TypeError` when it is not (ADR-0091).
    pub const TYP_24: Self = Self("TYP-24");
    /// A value of type `typing.Any` shall support every operation, bound when the program runs, and raise the `TypeError` or `AttributeError` CPython raises for an operation it does not support (ADR-0125, ADR-0126).
    pub const TYP_25: Self = Self("TYP-25");
    /// A function without a result annotation, other than a generator function, one that calls itself, a method that overrides or is overridden, and a function a library exports, shall return the type its `return` statements give (ADR-0092).
    pub const TYP_26: Self = Self("TYP-26");
    /// An unannotated local variable assigned an empty list, dict or set display shall take its item types from the first statement of the same function that adds to it (ADR-0092).
    pub const TYP_27: Self = Self("TYP-27");
    /// `typing.Literal` of `int`, `str`, `bytes`, `bool` and `None` constants shall be accepted, a constant passing for its literal type and `==`, `in` and `match` narrowing to it.
    pub const TYP_28: Self = Self("TYP-28");
    /// `typing.overload` shall be accepted on module functions and instance methods, each call checked against the first signature that takes its arguments and the body against every signature (ADR-0112).
    pub const TYP_29: Self = Self("TYP-29");
    /// `typing.Self` shall be accepted in the parameters and the result of an instance or a class method as the class the method is called through (ADR-0113).
    pub const TYP_30: Self = Self("TYP-30");
    /// A module function annotated to return `typing.TypeGuard[T]` or `typing.TypeIs[T]`, of a `T` a test of the value's class tells apart, shall narrow its first argument, a variable, where a call of it is tested, as CPython's type system reads them, and a result the argument's class does not bear out shall raise `TypeError`; `TypeIs` from the Python floor 3.13 (ADR-0114).
    pub const TYP_31: Self = Self("TYP-31");
    /// A class derived from `typing.TypedDict` shall be accepted, its instances being dicts whose keys it names and whose values it types, with `total`, `Required`, `NotRequired` and `ReadOnly`.
    pub const TYP_32: Self = Self("TYP-32");
    /// A statement that cannot run, because one before it in its block leaves the block or because a test of `True`, `False`, `isinstance` or a class pattern that the static types decide rules it out, shall be neither checked nor compiled, as CPython runs the program (ADR-0111).
    pub const TYP_34: Self = Self("TYP-34");
    /// `typing.overload` shall be accepted on static, class and special methods, inside functions and blocks, with decorated or generic implementations, in generic and protocol classes, on a method a derived class overrides, and in calls that unpack with `*` or `**` (ADR-0112).
    pub const TYP_35: Self = Self("TYP-35");
    /// `typing.Self` shall be accepted in a static method, in a generic or a protocol class, in an attribute's annotation, and inside another type such as `list[Self]` (ADR-0113).
    pub const TYP_36: Self = Self("TYP-36");
    /// `TypeGuard[T]` and `TypeIs[T]` shall be accepted of a `T` a test of the value's class does not tell apart, such as `list[int]`, and as a method's result (ADR-0114).
    pub const TYP_37: Self = Self("TYP-37");
    /// A string inside a subscripted annotation, such as `list["Node"]`, shall be read as the annotation it holds, as a string that is a whole annotation is.
    pub const TYP_39: Self = Self("TYP-39");
    /// The functional form `TypedDict(name, fields)`, a generic class derived from `typing.TypedDict`, and `**` of a mapping in a call of a `TypedDict` class shall be accepted, as CPython makes and reads them.
    pub const TYP_41: Self = Self("TYP-41");

    /// Every rule a diagnostic can name, in ID order.
    pub const ALL: &'static [Self] = &[
        Self::A_01,
        Self::CLI_07,
        Self::CLI_09,
        Self::CLI_12,
        Self::CLI_13,
        Self::CLI_14,
        Self::CLS_01,
        Self::CLS_02,
        Self::CLS_04,
        Self::CLS_05,
        Self::CLS_06,
        Self::CLS_07,
        Self::CLS_08,
        Self::CLS_09,
        Self::CLS_11,
        Self::CLS_12,
        Self::CLS_13,
        Self::CLS_14,
        Self::CLS_15,
        Self::CLS_16,
        Self::CLS_18,
        Self::CLS_19,
        Self::CLS_20,
        Self::CLS_21,
        Self::CLS_22,
        Self::CLS_23,
        Self::CLS_24,
        Self::CLS_25,
        Self::CLS_26,
        Self::CLS_27,
        Self::CLS_28,
        Self::CLS_29,
        Self::CLS_30,
        Self::CLS_31,
        Self::CLS_32,
        Self::CLS_33,
        Self::CLS_34,
        Self::CLS_35,
        Self::CLS_36,
        Self::CLS_38,
        Self::CLS_39,
        Self::CLS_40,
        Self::CLS_41,
        Self::CLS_43,
        Self::CLS_44,
        Self::CLS_45,
        Self::CLS_46,
        Self::CLS_47,
        Self::CLS_48,
        Self::CLS_49,
        Self::CLS_50,
        Self::CLS_53,
        Self::CLS_54,
        Self::CLS_55,
        Self::CLS_56,
        Self::CLS_57,
        Self::CLS_58,
        Self::CLS_59,
        Self::CLS_60,
        Self::CLS_61,
        Self::CLS_62,
        Self::CLS_63,
        Self::CLS_64,
        Self::CLS_65,
        Self::CST_03,
        Self::CST_04,
        Self::CST_05,
        Self::CST_06,
        Self::CST_07,
        Self::CST_08,
        Self::CST_09,
        Self::CST_10,
        Self::CST_11,
        Self::DAT_03,
        Self::DAT_05,
        Self::DAT_06,
        Self::DAT_07,
        Self::DAT_08,
        Self::DAT_09,
        Self::DAT_10,
        Self::DAT_12,
        Self::DAT_13,
        Self::DAT_14,
        Self::DAT_15,
        Self::DAT_16,
        Self::DAT_17,
        Self::DAT_18,
        Self::DAT_19,
        Self::DIA_08,
        Self::EXC_01,
        Self::EXC_05,
        Self::EXC_06,
        Self::EXC_07,
        Self::EXC_09,
        Self::EXC_12,
        Self::EXC_14,
        Self::EXC_15,
        Self::EXC_16,
        Self::EXC_17,
        Self::EXC_18,
        Self::EXC_20,
        Self::EXC_21,
        Self::EXP_02,
        Self::EXP_04,
        Self::EXP_06,
        Self::EXP_07,
        Self::EXP_08,
        Self::EXP_09,
        Self::EXP_10,
        Self::EXP_11,
        Self::EXP_12,
        Self::EXP_13,
        Self::EXP_14,
        Self::EXP_15,
        Self::EXP_16,
        Self::EXP_17,
        Self::EXP_18,
        Self::EXP_19,
        Self::EXP_20,
        Self::EXP_21,
        Self::EXP_22,
        Self::EXP_23,
        Self::EXP_24,
        Self::EXP_25,
        Self::EXP_26,
        Self::EXP_27,
        Self::FFI_01,
        Self::FFI_02,
        Self::FFI_03,
        Self::FFI_04,
        Self::FFI_05,
        Self::FFI_06,
        Self::FFI_07,
        Self::FFI_09,
        Self::FFI_10,
        Self::FFI_11,
        Self::FFI_16,
        Self::FUN_01,
        Self::FUN_03,
        Self::FUN_04,
        Self::FUN_05,
        Self::FUN_06,
        Self::FUN_07,
        Self::FUN_08,
        Self::FUN_09,
        Self::FUN_10,
        Self::FUN_12,
        Self::FUN_13,
        Self::FUN_15,
        Self::FUN_16,
        Self::FUN_17,
        Self::FUN_18,
        Self::FUN_19,
        Self::FUN_20,
        Self::FUN_21,
        Self::GEN_01,
        Self::GEN_02,
        Self::GEN_03,
        Self::GEN_04,
        Self::GEN_05,
        Self::GEN_06,
        Self::GEN_07,
        Self::GEN_08,
        Self::GEN_09,
        Self::GEN_10,
        Self::GEN_11,
        Self::GEN_12,
        Self::GEN_13,
        Self::GEN_14,
        Self::GEN_15,
        Self::GEN_16,
        Self::GEN_17,
        Self::GEN_18,
        Self::GEN_20,
        Self::GEN_21,
        Self::LEX_01,
        Self::LEX_06,
        Self::LEX_07,
        Self::LEX_08,
        Self::LEX_09,
        Self::LEX_10,
        Self::LEX_11,
        Self::LEX_12,
        Self::LEX_13,
        Self::LIB_01,
        Self::LIB_02,
        Self::LIB_03,
        Self::LIB_04,
        Self::LIB_05,
        Self::LIB_06,
        Self::LIB_07,
        Self::LIB_08,
        Self::LIB_10,
        Self::LIB_11,
        Self::LIB_12,
        Self::LIB_13,
        Self::LIB_14,
        Self::LIB_15,
        Self::LIB_16,
        Self::LIB_17,
        Self::LIB_18,
        Self::LIB_19,
        Self::LIB_20,
        Self::LIB_21,
        Self::LIB_23,
        Self::LIB_24,
        Self::LIB_25,
        Self::LIB_26,
        Self::LIB_27,
        Self::LIB_28,
        Self::LIB_29,
        Self::LIB_30,
        Self::LIB_32,
        Self::LIB_33,
        Self::LIB_34,
        Self::LIB_35,
        Self::LIB_36,
        Self::LIB_37,
        Self::LIB_38,
        Self::LIB_40,
        Self::LIB_41,
        Self::LIB_42,
        Self::LIB_43,
        Self::LIB_45,
        Self::LIB_46,
        Self::LIB_48,
        Self::LIB_49,
        Self::LIB_50,
        Self::LIB_51,
        Self::LIB_52,
        Self::MEM_07,
        Self::MEM_08,
        Self::MOD_01,
        Self::MOD_02,
        Self::MOD_05,
        Self::MOD_06,
        Self::MOD_09,
        Self::MOD_11,
        Self::MOD_12,
        Self::MOD_13,
        Self::MOD_14,
        Self::MOD_15,
        Self::MOD_17,
        Self::MOD_18,
        Self::MOD_19,
        Self::NFR_09,
        Self::SMT_01,
        Self::SMT_02,
        Self::SMT_04,
        Self::SMT_05,
        Self::SMT_06,
        Self::SMT_07,
        Self::SMT_08,
        Self::SMT_09,
        Self::SMT_10,
        Self::SMT_11,
        Self::SMT_12,
        Self::SMT_13,
        Self::SMT_14,
        Self::SMT_15,
        Self::STD_01,
        Self::STD_03,
        Self::STD_04,
        Self::TYP_01,
        Self::TYP_03,
        Self::TYP_05,
        Self::TYP_06,
        Self::TYP_08,
        Self::TYP_09,
        Self::TYP_10,
        Self::TYP_12,
        Self::TYP_13,
        Self::TYP_14,
        Self::TYP_15,
        Self::TYP_16,
        Self::TYP_17,
        Self::TYP_18,
        Self::TYP_19,
        Self::TYP_22,
        Self::TYP_23,
        Self::TYP_24,
        Self::TYP_25,
        Self::TYP_26,
        Self::TYP_27,
        Self::TYP_28,
        Self::TYP_29,
        Self::TYP_30,
        Self::TYP_31,
        Self::TYP_32,
        Self::TYP_34,
        Self::TYP_35,
        Self::TYP_36,
        Self::TYP_37,
        Self::TYP_39,
        Self::TYP_41,
    ];

    /// Returns the ID as text, such as `TYP-03`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

#[cfg(test)]
mod tests;
