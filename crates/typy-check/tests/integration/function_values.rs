//! Functions of the program as values of `Callable` types (FUN-05), and the rule that a
//! function fits a `Callable` only when no argument or result is converted (NFR-19).

use crate::common::{app, messages};

/// Two classes, the second derived from the first, and a function of each kind the cases use.
const DEFINITIONS: &str = "\
from typing import Callable


class Shape:
    pass


class Circle(Shape):
    pass


def of_shape(shape: Shape) -> None:
    pass


def of_circle(circle: Circle) -> None:
    pass


def make_shape() -> Shape:
    return Shape()


def make_circle() -> Circle:
    return Circle()


def of_float(value: float) -> float:
    return value


def of_optional(value: int | None) -> int:
    return 0


def of_int(value: int) -> int:
    return value


";

#[test]
fn nfr_19_a_function_fits_a_callable_when_nothing_is_converted() {
    for statement in [
        "f: Callable[[Circle], None] = of_shape",
        "f: Callable[[], Shape] = make_circle",
        "f: Callable[[int], int] = of_int",
        "f: Callable[[int | None], int] = of_optional",
        "f: list[Callable[[Circle], None]] = [of_shape, of_circle]",
        "def g(apply: Callable[[Callable[[int], int]], int]) -> int:\n    return apply(of_int)",
    ] {
        let source = format!("{DEFINITIONS}{statement}\n");
        assert_eq!(app(&source), Vec::<String>::new(), "{statement}");
    }
}

#[test]
fn nfr_19_a_function_whose_values_would_be_converted_is_refused() {
    for (statement, code) in [
        // Each pair below is held differently, so the code would read a value as another
        // type; a call by name converts or refuses each.
        ("f: Callable[[int], float] = of_float", "E0402"),
        ("f: Callable[[int], int] = of_optional", "E0402"),
        ("f: Callable[[int], int | None] = of_int", "E0402"),
        // A function of circles may not be given any shape, nor a shape taken as a circle.
        ("f: Callable[[Shape], None] = of_circle", "E0402"),
        ("f: Callable[[], Circle] = make_shape", "E0402"),
        ("f: Callable[[int, int], int] = of_int", "E0402"),
        (
            "def g(apply: Callable[[Shape], None]) -> None:\n    pass\ng(of_circle)",
            "E0404",
        ),
        (
            "def g() -> Callable[[int], float]:\n    return of_float",
            "E0405",
        ),
    ] {
        let source = format!("{DEFINITIONS}{statement}\n");
        assert_eq!(app(&source), [code], "{statement}");
    }
}

#[test]
fn fun_05_a_call_through_a_value_passes_one_argument_for_each_parameter_by_position() {
    let cases = [
        (
            "f = of_int\nprint(f(value=1))",
            "E0404",
            "a value of type Callable[[int], int] names no parameters, so `value=` cannot be passed",
        ),
        (
            "f = of_int\nprint(f())",
            "E0404",
            "a value of type Callable[[int], int] takes 1 argument, and 0 are given",
        ),
        (
            "f = make_shape\nprint(f(1, 2))",
            "E0404",
            "a value of type Callable[[], Shape] takes 0 arguments, and 2 are given",
        ),
        (
            "f = of_int\nprint(f('one'))",
            "E0404",
            "argument 1 must be an int, and this is a str",
        ),
    ];
    for (statement, code, message) in cases {
        let found = messages(&format!("{DEFINITIONS}{statement}\n"));
        assert_eq!(
            found,
            [(code.to_owned(), message.to_owned(), "FUN-05".to_owned())]
                .into_iter()
                .map(|(code, message, rule)| if message.starts_with("argument") {
                    (code, message, "TYP-01".to_owned())
                } else {
                    (code, message, rule)
                })
                .collect::<Vec<_>>(),
            "{statement}"
        );
    }
}

#[test]
fn fun_05_a_function_without_one_callable_type_is_not_a_value() {
    let cases = [
        (
            "def first[T](items: list[T]) -> T:\n    return items[0]\npick = first",
            "E0202",
            "the generic function `first` is a copy for each set of types, so it has no one value",
        ),
        (
            "def clamp(value: int, *, low: int) -> int:\n    return value\nlimit = clamp",
            "E0202",
            "`clamp` takes `low` by keyword only, and a `Callable` passes every argument by \
             position, so `clamp` has no `Callable` type",
        ),
        (
            "print(len)",
            "E0203",
            "`len` takes arguments of more than one type, so as a value it needs the \
             `Callable` type its context expects",
        ),
    ];
    for (statement, code, message) in cases {
        let found = messages(&format!("{DEFINITIONS}{statement}\n"));
        assert_eq!(found.len(), 1, "{statement}: {found:?}");
        assert_eq!((found[0].0.as_str(), found[0].1.as_str()), (code, message));
    }
}

#[test]
fn fun_05_a_callable_annotation_lists_its_parameter_types_and_its_result() {
    let cases = [
        (
            "h: Callable[..., int]",
            "`Callable[..., R]` takes any arguments, which TyPy cannot check",
        ),
        (
            "h: Callable",
            "a `Callable` annotation names its parameter types and its result, such as \
             `Callable[[int, str], bool]`",
        ),
        (
            "h: Callable[int, int]",
            "a `Callable` annotation names its parameter types and its result, such as \
             `Callable[[int, str], bool]`",
        ),
        (
            "h: Callable[[int]]",
            "a `Callable` annotation names its parameter types and its result, such as \
             `Callable[[int, str], bool]`",
        ),
    ];
    for (statement, message) in cases {
        let found = messages(&format!("{DEFINITIONS}{statement}\n"));
        assert_eq!(
            found,
            [("E0408".to_owned(), message.to_owned(), "FUN-05".to_owned())],
            "{statement}"
        );
    }
    let missing = messages(&format!("{DEFINITIONS}h: Callable[[Missing], int]\n"));
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert_eq!(missing[0].0, "E0205");
}

#[test]
fn fun_05_only_a_function_value_is_called() {
    let cases = [
        (
            "count = 3\ncount()",
            "`count` is an int and cannot be called",
        ),
        ("values = [1]\nvalues[0]()", "an int cannot be called"),
        (
            "class Box:\n    def __init__(self) -> None:\n        self.size = 1\nBox().size()",
            "`Box.size` is an int and cannot be called",
        ),
        (
            "f: Callable[[int], int] | None = None\nf(1)",
            "`f` is a Callable[[int], int] | None and cannot be called",
        ),
    ];
    for (statement, message) in cases {
        let found = messages(&format!("{DEFINITIONS}{statement}\n"));
        assert_eq!(
            found,
            [("E0401".to_owned(), message.to_owned(), "EXP-02".to_owned())],
            "{statement}"
        );
    }
}

#[test]
fn fun_05_an_attribute_called_before_its_type_is_known_is_e0310() {
    // `A.__init__` is checked before `B.__init__`, which gives `w` its type.
    let source = "def f(x: int) -> int:\n    return x\n\n\nclass A:\n    \
                  def __init__(self, b: \"B\") -> None:\n        self.v = b.w(1)\n\n\n\
                  class B:\n    def __init__(self) -> None:\n        self.w = f\n";
    let found = messages(source);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0].0.as_str(), found[0].1.as_str()),
        (
            "E0310",
            "the type of `B.w` is not known here, because `B.__init__` gives it and is checked \
             later"
        )
    );
}

#[test]
fn fun_05_a_function_value_compares_and_hashes_by_identity_and_never_orders() {
    let accepted = format!(
        "{DEFINITIONS}print(of_int == of_int, of_int is of_int, {{of_int: 1}}, \
         [of_int] == [of_int], of_int != of_float)\n"
    );
    assert_eq!(app(&accepted), Vec::<String>::new());
    let ordered = messages(&format!("{DEFINITIONS}print(of_int < of_int)\n"));
    assert_eq!(ordered.len(), 1, "{ordered:?}");
    assert_eq!(ordered[0].0, "E0407");
}

/// A class whose method a subclass overrides, and a static method, for the method cases.
const METHODS: &str = "\
class Shape:
    def area(self, scale: float) -> float:
        return scale

    @staticmethod
    def unit() -> int:
        return 1


class Square(Shape):
    def area(self, scale: float) -> float:
        return 4.0 * scale


";

#[test]
fn fun_05_a_method_read_through_an_instance_or_its_class_is_a_value() {
    for statement in [
        "f: Callable[[float], float] = Shape().area",
        "f: Callable[[float], float] = Square().area",
        "f: Callable[[Shape, float], float] = Shape.area",
        "f: Callable[[], int] = Shape.unit",
        "f: Callable[[], int] = Square().unit",
        "shapes = [Square(), Shape()]\nfs = [each.area for each in shapes]",
    ] {
        let source = format!("from typing import Callable\n\n\n{METHODS}{statement}\n");
        assert_eq!(app(&source), Vec::<String>::new(), "{statement}");
    }
}

#[test]
fn fun_05_a_bound_method_takes_the_parameters_after_self() {
    let source = format!(
        "from typing import Callable\n\n\n{METHODS}f: Callable[[Shape, float], float] = \
         Shape().area\n"
    );
    let found = messages(&source);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].1,
        "`f` was declared as Callable[[Shape, float], float] and is assigned a \
         Callable[[float], float]"
    );
}

#[test]
fn fun_09_a_method_a_subclass_defines_again_otherwise_is_a_value_of_the_base_s_type() {
    let cases = [
        // A static method that a subclass defines again as a method.
        "class B:\n    @staticmethod\n    def s() -> int:\n        return 1\n\
         class D(B):\n    def s(self) -> int:\n        return 2\n\
         f: Callable[[], int] = B().s\n",
        // A method whose override returns a type held otherwise.
        "class B:\n    def v(self) -> int | None:\n        return None\n\
         class D(B):\n    def v(self) -> int:\n        return 1\n\
         f: Callable[[], int | None] = B().v\n",
        // A method that a subclass defines again as a static method.
        "class B:\n    def v(self) -> int:\n        return 0\n\
         class D(B):\n    @staticmethod\n    def v() -> int:\n        return 1\n\
         f: Callable[[], int] = B().v\n",
        // An override adapted to the method between, read through the first base.
        "class A:\n    def m(self, x: int) -> int | None:\n        return None\n\
         class P(A):\n    def m(self, x: int) -> int:\n        return x\n\
         class Q(P):\n    def m(self, x: int | None) -> int:\n        return 7\n\
         f: Callable[[int], int | None] = A().m\n",
        // A method of a protocol, read through a protocol value.
        "from typing import Protocol\nclass P(Protocol):\n    def n(self) -> int: ...\n\
         def f(p: P) -> None:\n    g: Callable[[], int] = p.n\n",
    ];
    for case in cases {
        let source = format!("from collections.abc import Callable\n{case}");
        assert_eq!(app(&source), Vec::<String>::new(), "{case}");
    }
}

#[test]
fn fun_17_a_property_read_through_its_class_is_planned() {
    let source = "class Box:\n    @property\n    def v(self) -> int:\n        return 1\n\
                  class Big(Box):\n    pass\nf = Box.v\ng = Big.v\n";
    let message = |class: &str| {
        (
            "E0201".to_owned(),
            format!(
                "`{class}.v` is a property, and a property read through its class as a value is \
                 planned for TyPy 1.0 (FUN-17)"
            ),
            "FUN-17".to_owned(),
        )
    };
    assert_eq!(messages(source), [message("Box"), message("Big")]);
}

#[test]
fn fun_05_a_method_without_one_callable_type_is_not_a_value() {
    let cases = [
        (
            "class B:\n    def pick[T](self, items: list[T]) -> T:\n        return items[0]\n\
             f = B().pick\n",
            "the method `B.pick` has type parameters of its own, so it is a copy for each set \
             of types and has no one value",
        ),
        (
            "class B:\n    def put(self, *, item: int) -> None:\n        pass\nf = B.put\n",
            "`B.put` takes `item` by keyword only, and a `Callable` passes every argument by \
             position, so `B.put` has no `Callable` type",
        ),
    ];
    for (source, message) in cases {
        let found = messages(source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!(
            (found[0].0.as_str(), found[0].1.as_str()),
            ("E0202", message)
        );
    }
    let assigned = messages(&format!("{METHODS}Square().area = Shape().area\n"));
    assert_eq!(
        assigned,
        [(
            "E0414".to_owned(),
            "`Square.area` is a method, which an assignment does not replace".to_owned(),
            "CLS-02".to_owned()
        )]
    );
}

#[test]
fn fun_05_a_key_is_a_function_value_of_one_item_whose_results_order() {
    let accepted = "class Box:\n    def __init__(self, size: int) -> None:\n        \
                    self.size = size\n\n    def measure(self, other: int) -> int:\n        \
                    return self.size + other\n\n\ndef size(text: str) -> int:\n    \
                    return len(text)\n\n\nwords = [\"a\"]\nnumbers = [1, 2]\n\
                    print(sorted(words, key=size), min(words, key=size, default=\"x\"))\n\
                    print(max(numbers, key=Box(1).measure), max(1, 2, key=Box(2).measure))\n\
                    words.sort(reverse=True, key=size)\nwords.sort(key=None)\n\
                    print(min(1, 2, key=None), sorted(words, key=None))\n";
    assert_eq!(app(accepted), Vec::<String>::new());
    let cases = [
        (
            "print(sorted(words, key=3))",
            "E0404",
            "the `key` of `sorted` is called with each item, of type str, and this is an int",
        ),
        (
            "print(min(words, key=of_int))",
            "E0404",
            "the `key` of `min` is called with each item, of type str, and this is a \
             Callable[[int], int]",
        ),
        (
            "words.sort(key=of_int)",
            "E0404",
            "the `key` of `sort` is called with each item, of type str, and this is a \
             Callable[[int], int]",
        ),
        (
            "print(max(words, key=boxed))",
            "E0407",
            "Box and Box cannot be compared",
        ),
        (
            "words.sort(1, key=size)",
            "E0404",
            "`sort` takes no positional arguments",
        ),
        (
            "words.sort(key=size, other=True)",
            "E0404",
            "`sort` has no parameter named `other`",
        ),
        (
            "print(any(words, key=size))",
            "E0404",
            "`any` has no parameter named `key`",
        ),
        (
            "print(min(1, 2.0, key=of_int))",
            "E0404",
            "the arguments of `min` must have one type, because CPython returns one of them \
             unchanged; they are int and float",
        ),
    ];
    let definitions = "class Box:\n    pass\n\n\ndef size(text: str) -> int:\n    \
                       return len(text)\n\n\ndef boxed(text: str) -> Box:\n    return Box()\n\n\n\
                       def of_int(value: int) -> int:\n    return value\n\n\nwords = [\"a\"]\n";
    for (statement, code, message) in cases {
        let found = messages(&format!("{definitions}{statement}\n"));
        assert_eq!(found.len(), 1, "{statement}: {found:?}");
        assert_eq!(
            (found[0].0.as_str(), found[0].1.as_str()),
            (code, message),
            "{statement}"
        );
    }
}

#[test]
fn fun_08_a_builtin_function_takes_the_callable_its_context_expects() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "def apply(function: Callable[[int], str], value: int) -> str:\n",
        "    return function(value)\n",
        "words = ['pear', 'fig']\n",
        "print(sorted(words, key=len), max(words, key=len), min([3, -5], key=abs))\n",
        "measure: Callable[[str], int] = len\n",
        "letter = chr\n",
        "code = ord\n",
        "print(apply(chr, 97), apply(repr, 5), measure is len, len == measure, letter(66), code('a'))\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn fun_08_a_builtin_function_that_does_not_fit_its_context_is_refused() {
    let cases = [
        (
            "from collections.abc import Callable\nmeasure: Callable[[str], float] = len\n",
            "E0404",
            "`len` called with a str gives an int, and this `Callable` returns float",
        ),
        (
            "print(sorted([1, 2], key=len))\n",
            "E0404",
            "the argument of `len` must be a str, and this is an int",
        ),
        (
            "measure = abs\n",
            "E0203",
            "`abs` takes arguments of more than one type, so as a value it needs the `Callable` \
             type its context expects",
        ),
    ];
    for (source, code, message) in cases {
        let found = messages(source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!(
            (found[0].0.as_str(), found[0].1.as_str()),
            (code, message),
            "{source}"
        );
    }
}

#[test]
fn fun_08_a_name_the_program_binds_is_not_the_builtin() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "def len(text: str) -> int:\n",
        "    return 0\n",
        "measure: Callable[[str], int] = len\n",
        "print(sorted(['a'], key=len))\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn fun_08_enumerate_zip_and_reversed_are_values_only_where_a_call_of_them_is() {
    for statement in [
        "x = enumerate",
        "f: Callable[[list[int]], Iterator[int]] = reversed",
        "pairs = list(map(zip, [[1]], [[2]]))",
    ] {
        let source = format!("from collections.abc import Callable, Iterator\n{statement}\n");
        let found = messages(&source);
        assert_eq!(found.len(), 1, "{statement}: {found:?}");
        assert_eq!(found[0].0, "E0201");
        assert!(
            found[0].1.ends_with(
                "outside a `for` loop, a comprehension or an iterable argument is planned for \
                 TyPy 1.1 (LIB-45)"
            ),
            "{statement}: {found:?}"
        );
    }
}

#[test]
fn fun_08_a_method_of_a_builtin_type_read_through_the_type_is_a_value() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "words = ['pear', 'Fig']\n",
        "print(sorted(words, key=str.lower), max(words, key=str.upper))\n",
        "shout: Callable[[str], str] = str.upper\n",
        "add: Callable[[list[int], int], None] = list.append\n",
        "keys: Callable[[dict[str, int]], list[str]] = dict.copy\n",
        "print(shout is str.upper, shout == str.upper)\n",
    );
    let found = messages(source);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].1,
        "`dict.copy` called with a dict[str, int] gives a dict[str, int], and this `Callable` \
         returns list[str]"
    );
}

#[test]
fn fun_08_a_method_of_a_builtin_type_takes_that_type_first() {
    let cases = [
        (
            "from collections.abc import Callable\nshout: Callable[[int], str] = str.upper\n",
            "E0404",
            "`str.upper` takes a str as its first argument, and this `Callable` passes an int",
        ),
        (
            "shout = str.upper\n",
            "E0203",
            "`str.upper` as a value needs the `Callable` type its context expects",
        ),
    ];
    for (source, code, message) in cases {
        let found = messages(source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!(
            (found[0].0.as_str(), found[0].1.as_str()),
            (code, message),
            "{source}"
        );
    }
}

#[test]
fn fun_08_a_function_of_math_or_sys_takes_the_callable_its_context_expects() {
    let source = concat!(
        "import math\n",
        "import sys\n",
        "from collections.abc import Callable\n",
        "from math import sqrt as root\n",
        "floor_of: Callable[[float], int] = math.floor\n",
        "square_root: Callable[[float], float] = root\n",
        "limit: Callable[[], int] = sys.getrecursionlimit\n",
        "print(sorted([2.5, -1.5], key=math.fabs), square_root is math.sqrt, limit())\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn fun_08_a_function_of_a_module_a_function_imports_is_a_value() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "def measure() -> int:\n",
        "    import math as numbers\n",
        "    floor_of: Callable[[float], int] = numbers.floor\n",
        "    return floor_of(2.5)\n",
        "print(measure())\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn fun_08_a_method_read_through_a_builtin_value_binds_it() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "words: list[str] = []\n",
        "add: Callable[[str], None] = words.append\n",
        "join: Callable[[list[str]], str] = '-'.join\n",
        "print(sorted(['b', 'a'], key='ab'.index), add, join)\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
    let cases = [
        (
            "words = ['a']\nadd = words.append\n",
            "E0203",
            "`append` of a list[str] as a value needs the `Callable` type its context expects",
        ),
        (
            "from collections.abc import Callable\nwords = ['a']\n\
             add: Callable[[int], None] = words.append\n",
            "E0404",
            "`object` of `append` must be a str, and this is an int",
        ),
    ];
    for (source, code, message) in cases {
        let found = messages(source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!(
            (found[0].0.as_str(), found[0].1.as_str()),
            (code, message),
            "{source}"
        );
    }
}

#[test]
fn fun_14_a_builtin_type_is_a_function_of_its_arguments() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "print(sorted(['10', '9'], key=int), sorted([10, 9], key=str))\n",
        "parse: Callable[[str], int] = int\n",
        "items: Callable[[str], list[str]] = list\n",
        "print(parse('4'), items('ab'), parse == int)\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
    let found =
        messages("from collections.abc import Callable\nparse: Callable[[list[int]], int] = int\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0404");
}

#[test]
fn fun_16_a_class_as_a_callable_is_planned() {
    let source = "from collections.abc import Callable\nclass Box:\n    def __init__(self, size: int) -> None:\n        self.size = size\nmake: Callable[[int], Box] = Box\n";
    assert_eq!(
        messages(source),
        [(
            "E0201".to_owned(),
            "the class `Box` as a `Callable` value is planned for TyPy 0.14 (FUN-16)".to_owned(),
            "FUN-16".to_owned(),
        )]
    );
}

#[test]
fn lib_23_callable_takes_one_value_by_position() {
    let cases = [
        (
            "print(callable())\n",
            "callable() takes exactly one argument (0 given)",
        ),
        (
            "print(callable(1, 2))\n",
            "callable() takes exactly one argument (2 given)",
        ),
        (
            "print(callable(obj=1))\n",
            "callable() takes no keyword arguments",
        ),
    ];
    for (source, message) in cases {
        let found = messages(source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!(
            (found[0].0.as_str(), found[0].1.as_str()),
            ("E0404", message)
        );
    }
    assert_eq!(
        app("def f() -> None:\n    pass\nprint(callable(f), callable(len), callable(1))\n"),
        Vec::<String>::new()
    );
}

#[test]
fn fun_13_a_function_with_defaults_or_variadic_parameters_fits_through_an_adapter() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "def total(*values: int) -> int:\n",
        "    return sum(values)\n",
        "def scale(value: int, by: int = 2) -> int:\n",
        "    return value * by\n",
        "def pick(first: int, *rest: int, **named: int) -> int:\n",
        "    return first\n",
        "def apply(function: Callable[[int, int], int]) -> int:\n",
        "    return function(1, 2)\n",
        "twice: Callable[[int], int] = scale\n",
        "summed: Callable[[int, int, int], int] = total\n",
        "print(apply(total), apply(pick), sorted([3, 1], key=scale), twice is scale, summed is total)\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
    let cases = [
        (
            "from collections.abc import Callable\ndef scale(value: int, by: int = 2) -> int:\n    \
             return value\nf: Callable[[str], int] = scale\n",
            "E0404",
        ),
        (
            "def total(*values: int) -> int:\n    return 0\nf = total\n",
            "E0203",
        ),
    ];
    for (source, code) in cases {
        let found = messages(source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!(found[0].0, code, "{source}");
    }
}

#[test]
fn fun_09_a_class_method_read_as_a_value_binds_its_class() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "class Box:\n",
        "    @classmethod\n",
        "    def make(cls, size: int) -> int:\n",
        "        return size\n",
        "class BigBox(Box):\n",
        "    pass\n",
        "box: Box = BigBox()\n",
        "made: Callable[[int], int] = Box.make\n",
        "through: Callable[[int], int] = box.make\n",
        "print(made(1), through(2), made == Box.make, BigBox.make)\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
    let generic = concat!(
        "class Box[T]:\n",
        "    @classmethod\n",
        "    def make(cls) -> int:\n",
        "        return 1\n",
        "box = Box[int]()\n",
        "made = box.make\n",
    );
    let found = messages(generic);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0].0.as_str(), found[0].2.as_str()),
        ("E0201", "CLS-30")
    );
}

#[test]
fn fun_09_a_static_method_read_through_an_instance_is_its_classs_own() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "class Box:\n",
        "    @staticmethod\n",
        "    def double(value: int) -> int:\n",
        "        return value * 2\n",
        "class BigBox(Box):\n",
        "    @staticmethod\n",
        "    def double(value: int) -> int:\n",
        "        return value * 20\n",
        "box: Box = BigBox()\n",
        "chosen: Callable[[int], int] = box.double\n",
        "print(chosen(1), chosen is BigBox.double)\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn fun_06_a_decorated_function_binds_what_its_decorators_return() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "def trace(function: Callable[[int], int]) -> Callable[[int], int]:\n",
        "    def wrapper(value: int) -> int:\n",
        "        return function(value)\n",
        "    return wrapper\n",
        "def twice[T](function: Callable[[T], T]) -> Callable[[T], T]:\n",
        "    return lambda value: function(function(value))\n",
        "@trace\n",
        "def increment(value: int) -> int:\n",
        "    return value + 1\n",
        "@twice\n",
        "def shout(text: str) -> str:\n",
        "    return text + '!'\n",
        "def outer() -> int:\n",
        "    @trace\n",
        "    def inner(value: int) -> int:\n",
        "        return value\n",
        "    return inner(3)\n",
        "print(increment(1), shout('a'), outer())\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
    // A `Callable` names no parameters, so a decorated function takes none by keyword.
    let keyword = concat!(
        "from collections.abc import Callable\n",
        "def trace(function: Callable[[int], int]) -> Callable[[int], int]:\n",
        "    return function\n",
        "@trace\n",
        "def increment(value: int) -> int:\n",
        "    return value + 1\n",
        "print(increment(value=1))\n",
    );
    assert_eq!(app(keyword), ["E0404"]);
}

#[test]
fn fun_06_a_decorated_function_inside_a_block_of_a_function_binds_what_its_decorators_return() {
    let definitions = "from collections.abc import Callable\n\
                       def keep(function: Callable[[int], int]) -> Callable[[int], int]:\n    \
                       return function\n";
    // Each `BODY` stands for the decorated function and a call of it, at its indentation.
    let blocks = [
        "    if flag:\nBODY",
        "    for _ in range(2):\nBODY",
        "    while flag:\nBODY        break\n",
        "    with open('x') as _:\nBODY",
        "    try:\nBODY    except ValueError:\n        pass\n",
        "    try:\n        pass\n    except ValueError:\nBODY",
        "    try:\n        pass\n    except ValueError:\n        pass\n    else:\nBODY",
        "    try:\n        pass\n    finally:\nBODY",
        "    match flag:\n        case True:\n    BODY",
    ];
    for block in blocks {
        let body = "        @keep\n        def inner(value: int) -> int:\n            return value\n\
                    \x20       print(inner(1))\n";
        let body = if block.ends_with("    BODY") {
            body.lines().fold(String::new(), |mut text, line| {
                text.push_str("    ");
                text.push_str(line);
                text.push('\n');
                text
            })
        } else {
            body.to_owned()
        };
        let block = block.replace("    BODY", "BODY").replace("BODY", &body);
        let source = format!("{definitions}def outer(flag: bool) -> None:\n{block}");
        assert_eq!(app(&source), Vec::<String>::new(), "{source}");
    }
    // A function in a block of the module is refused as planned, and its decorators are not.
    let module = format!(
        "{definitions}if True:\n    @keep\n    def inner(value: int) -> int:\n        \
         return value\n"
    );
    assert_eq!(app(&module), ["E0201"]);
}

#[test]
fn fun_16_a_built_in_exception_class_as_a_callable_is_planned() {
    let found = messages(
        "from collections.abc import Callable\nmake: Callable[[str], ValueError] = ValueError\n",
    );
    assert!(
        found
            .iter()
            .any(|(code, _, rule)| code == "E0201" && rule == "FUN-16"),
        "{found:?}"
    );
}

#[test]
fn issubclass_takes_no_keyword_arguments() {
    let found = messages("print(issubclass(int, object, flag=True))\n");
    assert!(
        found
            .iter()
            .any(|(code, text, _)| code == "E0404"
                && text == "issubclass() takes no keyword arguments"),
        "{found:?}"
    );
}

#[test]
fn fun_19_a_function_with_star_args_read_through_its_module_without_a_callable_type_is_refused() {
    let found = crate::common::codes(&[
        (
            "app.py",
            "import helpers\n\nkeep = helpers.total\nprint(keep(1, 2))\n",
        ),
        (
            "helpers.py",
            "def total(*values: int) -> int:\n    return sum(values)\n",
        ),
    ]);
    assert_eq!(found, vec!["E0203".to_owned()]);
}

#[test]
fn fun_08_a_method_of_a_builtin_type_needs_a_callable_that_passes_its_receiver() {
    let source = "from collections.abc import Callable\nshout: Callable[[], str] = str.upper\n";
    let found = messages(source);
    assert!(
        found.iter().any(|(code, text, _)| code == "E0404"
            && text
                == "`str.upper` takes a str as its first argument, and this `Callable` passes \
                    no argument"),
        "{found:?}"
    );
}

#[test]
fn fun_05_a_generic_function_where_a_callable_is_expected_has_no_one_value() {
    let source = "from collections.abc import Callable\n\n\n\
                  def first[T](value: T, other: T | None = None) -> T:\n    return value\n\n\n\
                  def apply(function: Callable[[int], int]) -> int:\n    return function(1)\n\n\n\
                  print(apply(first))\n";
    let found = messages(source);
    assert!(
        found.iter().any(|(code, text, _)| code == "E0202"
            && text
                == "the generic function `first` is a copy for each set of types, so it has no \
                    one value"),
        "{found:?}"
    );
}

#[test]
fn fun_08_a_method_of_a_generator_held_as_an_object_needs_a_callable_type() {
    let source = "from collections.abc import Generator\n\n\n\
                  def count() -> Generator[int, None, None]:\n    yield 1\n\n\n\
                  def keep(value: object) -> None:\n    pass\n\n\n\
                  numbers = count()\nkeep(numbers.close)\n";
    let found = messages(source);
    assert!(
        found.iter().any(|(code, text, _)| code == "E0203"
            && text
                == "`close` of a Generator[int, None, None] as a value needs the `Callable` \
                    type its context expects"),
        "{found:?}"
    );
}
