//! Tests of checking protocols through the public API (GEN-04, GEN-05, GEN-10): which
//! classes satisfy a protocol, and where a protocol may be named.

use crate::common::app;

/// A protocol and two classes that satisfy it, each test's program starts with.
const SHAPES: &str = concat!(
    "from typing import Protocol\n",
    "import typing\n",
    "class Shape(Protocol):\n",
    "    sides: int\n",
    "    def area(self) -> float: ...\n",
    "    def scaled(self, factor: float) -> float:\n",
    "        ...\n",
    "class Named(typing.Protocol):\n",
    "    def name(self) -> str: ...\n",
    "class Base:\n",
    "    def __init__(self) -> None:\n",
    "        self.sides = 4\n",
    "    def area(self) -> float:\n",
    "        return 1.0\n",
    "class Square(Base):\n",
    "    def scaled(self, factor: float, extra: float = 1.0) -> float:\n",
    "        return factor * extra\n",
    "    def name(self) -> str:\n",
    "        return 'square'\n",
);

#[test]
fn a_class_with_the_members_of_a_protocol_satisfies_it() {
    let program = concat!(
        "def describe(shape: Shape, named: Named) -> str:\n",
        "    return named.name() + str(shape.area() + shape.sides)\n",
        "def total[S: Shape](shapes: list[S]) -> float:\n",
        "    return sum([shape.scaled(2.0) for shape in shapes], 0.0)\n",
        "def first(shapes: list[Shape]) -> float:\n",
        "    return shapes[0].area()\n",
        "class Report:\n",
        "    def line(self, shape: Shape) -> str:\n",
        "        return describe(shape, Square())\n",
        "    @staticmethod\n",
        "    def area_of(shape: Shape) -> float:\n",
        "        return shape.area()\n",
        "...\n",
        "print(describe(Square(), Square()), total([Square()]), first([Square()]))\n",
        "print(Report().line(Square()), Report.area_of(Square()))\n",
    );
    assert_eq!(app(&format!("{SHAPES}{program}")), Vec::<String>::new());
}

#[test]
fn a_class_without_a_member_of_the_protocol_is_refused() {
    let cases: &[(&str, &str)] = &[
        // No method, a static method, another parameter name, another type, and a
        // parameter the protocol's method does not take, without a default.
        ("class C:\n    sides = 1\n", "E0404"),
        (
            "class C(Base):\n    @staticmethod\n    def scaled(factor: float) -> float:\n        return factor\n",
            "E0404",
        ),
        (
            "class C(Base):\n    def scaled(self, size: float) -> float:\n        return size\n",
            "E0404",
        ),
        (
            "class C(Base):\n    def scaled(self, factor: int) -> float:\n        return 1.0\n",
            "E0404",
        ),
        (
            "class C(Base):\n    def scaled(self, factor: float, extra: float) -> float:\n        return factor\n",
            "E0404",
        ),
        (
            "class C(Base):\n    def scaled(self) -> float:\n        return 1.0\n",
            "E0404",
        ),
        (
            "class C(Base):\n    def scaled(self, factor: float) -> str:\n        return ''\n",
            "E0404",
        ),
        // No attribute, and an attribute of another type.
        (
            "class C:\n    def area(self) -> float:\n        return 1.0\n    def scaled(self, factor: float) -> float:\n        return 1.0\n",
            "E0404",
        ),
        (
            "class C:\n    def __init__(self) -> None:\n        self.sides = 'four'\n    def area(self) -> float:\n        return 1.0\n    def scaled(self, factor: float) -> float:\n        return 1.0\n",
            "E0404",
        ),
    ];
    for (class, code) in cases {
        let program = format!("{SHAPES}{class}def f(shape: Shape) -> None:\n    pass\nf(C())\n");
        assert_eq!(app(&program), vec![code.to_string()], "{class}");
    }
}

#[test]
fn a_value_that_is_not_an_instance_does_not_satisfy_a_protocol() {
    let cases = [
        "def f(shape: Shape) -> None:\n    pass\nf(1)\n",
        // A copy checks what its type argument gives.
        "def g(shape: Shape) -> None:\n    pass\ndef f[T](value: T) -> None:\n    g(value)\nf(1)\n",
    ];
    for program in cases {
        assert_eq!(
            app(&format!("{SHAPES}{program}")),
            vec!["E0404".to_string()],
            "{program}"
        );
    }
}

#[test]
fn a_protocol_is_refused_where_typy_does_not_hold_one() {
    let cases: &[(&str, &str)] = &[
        // GEN-05 and calling the protocol.
        ("print(isinstance(Square(), Shape))\n", "E0401"),
        ("Shape()\n", "E0401"),
        ("x: Protocol = Square()\n", "E0408"),
        // GEN-10: a value of a class that does not satisfy the protocol.
        ("def f() -> Shape:\n    return Base()\n", "E0405"),
        ("x: list[Shape] = [Square(), Base()]\n", "E0409"),
        // GEN-17: a member a protocol value assigns must be an attribute of its type, and a
        // class derived from a protocol defines each member whose body is `...`.
        ("x: Shape = Square()\nx.sides = 'three'\n", "E0402"),
        ("x: Shape = Square()\nx.area = 3\n", "E0414"),
        ("class C(Shape):\n    pass\nprint(C())\n", "E0404"),
    ];
    for (program, code) in cases {
        let found = app(&format!("{SHAPES}{program}"));
        assert_eq!(
            found.first().map(String::as_str),
            Some(*code),
            "{program}\n{found:?}"
        );
    }
}

#[test]
fn a_protocol_types_values_of_the_classes_that_satisfy_it() {
    let cases = [
        "def f() -> Shape:\n    return Square()\nprint(f().area() + f().scaled(2.0))\n",
        "x: list[Shape] = [Square(), Square()]\nprint(x[0].sides + len(x))\n",
        "class C:\n    def __init__(self, shape: Shape) -> None:\n        self.shape = shape\nprint(C(Square()).shape.area())\n",
        "x: dict[str, Shape] = {'a': Square()}\ny: Shape | None = None\nprint(x['a'] == x['a'], y is None)\n",
        "x: Shape = Square()\nif isinstance(x, Square):\n    print(x.name())\n",
    ];
    for program in cases {
        assert_eq!(
            app(&format!("{SHAPES}{program}")),
            Vec::<String>::new(),
            "{program}"
        );
    }
}

#[test]
fn a_protocol_value_meets_what_it_does_not_hold() {
    let cases: &[(&str, &[&str])] = &[
        // An exception class is never a protocol value.
        (
            "class Failure(Exception):\n    pass\nx: Shape = Square()\n",
            &[],
        ),
        ("x: Shape = Square()\nprint(x.missing)\n", &["E0414"]),
        (
            "def f(s: Square | None) -> Shape:\n    return s\n",
            &["E0405"],
        ),
        ("def f(s: Named) -> Shape:\n    return s\n", &["E0405"]),
        ("x: Shape = 'text'\n", &["E0402"]),
    ];
    for (program, expected) in cases {
        assert_eq!(app(&format!("{SHAPES}{program}")), *expected, "{program}");
    }
}

#[test]
fn a_parameter_with_a_default_in_the_protocol_needs_one_in_the_class() {
    let program = concat!(
        "from typing import Protocol\n",
        "class Sized(Protocol):\n",
        "    def size(self, scale: int = 1) -> int: ...\n",
        "class Kept:\n",
        "    def size(self, scale: int = 2) -> int:\n",
        "        return scale\n",
        "class Lacking:\n",
        "    def size(self, scale: int) -> int:\n",
        "        return scale\n",
        "def measure[S: Sized](item: S) -> int:\n",
        "    return item.size()\n",
        "def through(item: Sized) -> int:\n",
        "    return measure(item)\n",
        "print(measure(Kept()), through(Kept()))\n",
    );
    assert_eq!(app(program), Vec::<String>::new());
    let refused = format!("{program}print(measure(Lacking()))\n");
    assert_eq!(app(&refused), ["E0404"]);
}

#[test]
fn gen_13_a_generic_protocol_takes_its_arguments_from_the_class_given() {
    let source = concat!(
        "from typing import Protocol\n",
        "class Pair[K, V](Protocol):\n",
        "    key: K\n",
        "    def value(self) -> V: ...\n",
        "class Entry:\n",
        "    def __init__(self, key: str, amount: float) -> None:\n",
        "        self.key = key\n",
        "        self.amount = amount\n",
        "    def value(self) -> float:\n",
        "        return self.amount\n",
        "def describe[K, V](pair: Pair[K, V]) -> tuple[K, V]:\n",
        "    return (pair.key, pair.value())\n",
        "held: Pair[str, float] = Entry('a', 1.5)\n",
        "print(describe(Entry('a', 2.5)), held.value())\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
    let wrong = format!("{source}wrong: Pair[str, int] = Entry('b', 1.5)\n");
    assert_eq!(app(&wrong), vec!["E0402".to_owned()]);
}

#[test]
fn gen_13_a_copy_of_a_generic_protocol_bounds_a_parameter_as_it_is() {
    let source = concat!(
        "from typing import Protocol\n",
        "class Getter[T](Protocol):\n",
        "    def get(self) -> T: ...\n",
        "class Box:\n",
        "    def get(self) -> int:\n",
        "        return 1\n",
        "class Holder[T]:\n",
        "    def __init__(self, item: T) -> None:\n",
        "        self.item = item\n",
        "def twice(source: Getter[int]) -> int:\n",
        "    return source.get() * 2\n",
        "def held[H: Holder[int]](holder: H) -> int:\n",
        "    return holder.item\n",
        "print(twice(Box()), held(Holder(3)))\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn gen_17_a_member_of_another_kind_needs_one_of_its_kind() {
    let protocol = concat!(
        "from typing import ClassVar, Protocol\n",
        "class Kind(Protocol):\n",
        "    @staticmethod\n",
        "    def kind() -> str: ...\n",
        "class Made(Protocol):\n",
        "    @classmethod\n",
        "    def make(cls) -> int: ...\n",
        "class Unit(Protocol):\n",
        "    unit: ClassVar[str]\n",
        "class Level(Protocol):\n",
        "    @property\n",
        "    def level(self) -> int: ...\n",
        "    @level.setter\n",
        "    def level(self, value: int) -> None: ...\n",
    );
    let cases: &[(&str, &str)] = &[
        ("class C:\n    pass\nx: Kind = C()\n", "E0402"),
        (
            "class C:\n    @staticmethod\n    def kind(extra: int) -> str:\n        return ''\nx: Kind = C()\n",
            "E0402",
        ),
        ("class C:\n    pass\nx: Made = C()\n", "E0402"),
        (
            "class C:\n    @classmethod\n    def make(cls) -> str:\n        return ''\nx: Made = C()\n",
            "E0402",
        ),
        (
            "class C:\n    unit: ClassVar[int] = 1\nx: Unit = C()\n",
            "E0402",
        ),
        ("class C:\n    pass\nx: Level = C()\n", "E0402"),
        (
            "class C:\n    @property\n    def level(self) -> int:\n        return 1\nx: Level = C()\n",
            "E0402",
        ),
        (
            "class C:\n    def __init__(self) -> None:\n        self.level = 'high'\nx: Level = C()\n",
            "E0402",
        ),
    ];
    for (program, code) in cases {
        let found = app(&format!("{protocol}{program}"));
        assert_eq!(
            found.first().map(String::as_str),
            Some(*code),
            "{program}\n{found:?}"
        );
    }
}

#[test]
fn gen_17_a_built_in_value_needs_each_member_a_built_in_type_has() {
    let cases: &[(&str, &str)] = &[
        // An attribute a protocol value assigns, a static method and a special method TyPy
        // reaches through no operator are not a built-in value's.
        (
            "from typing import Protocol\nclass Named(Protocol):\n    name: str\nx: Named = 'a'\n",
            "E0402",
        ),
        (
            "from typing import Protocol\nclass Maker(Protocol):\n    @staticmethod\n    def make() -> int: ...\nx: Maker = 1\n",
            "E0402",
        ),
        (
            "from typing import Protocol\nclass Added(Protocol):\n    def __radd__(self, other: int) -> int: ...\nx: Added = 1\n",
            "E0402",
        ),
        // `None` is no built-in value a protocol describes.
        (
            "from typing import Protocol\nclass HasLen(Protocol):\n    def __len__(self) -> int: ...\ndef size(item: HasLen) -> int:\n    return 0\nprint(size(None))\n",
            "E0404",
        ),
        // The reason of each refusal is its own.
        (
            "from typing import Protocol\nclass HasLen(Protocol):\n    def __len__(self) -> int: ...\nx: HasLen = 5\ny: HasLen = 2.5\n",
            "E0402",
        ),
    ];
    for (program, code) in cases {
        let found = app(program);
        assert_eq!(
            found.first().map(String::as_str),
            Some(*code),
            "{program}\n{found:?}"
        );
    }
}

#[test]
fn gen_17_a_member_that_raises_not_implemented_error_is_abstract() {
    let protocol = concat!(
        "from typing import Protocol\n",
        "class Shape(Protocol):\n",
        "    def area(self) -> float:\n",
        "        raise NotImplementedError\n",
        "    def name(self) -> str:\n",
        "        raise NotImplementedError('no name')\n",
        "    def sides(self) -> int:\n",
        "        raise ValueError('none')\n",
    );
    let refused = format!("{protocol}class C(Shape):\n    pass\nprint(C())\n");
    assert_eq!(app(&refused), ["E0404"]);
    let accepted = format!(
        "{protocol}class C(Shape):\n    def area(self) -> float:\n        return 1.0\n    def name(self) -> str:\n        return 'c'\nprint(C().name())\n"
    );
    assert_eq!(app(&accepted), Vec::<String>::new());
}

#[test]
fn gen_17_a_constrained_parameter_beside_another_member_takes_its_first_constraint() {
    // `S` no argument gives, which the result does not name, takes `str`.
    let accepted = "def size[S: (str, bytes)](given: int | S) -> int:\n    \
                    if isinstance(given, int):\n        return given\n    return len(given)\n\n\n\
                    print(size(3), size('ab'), size(b'xyz'))\n";
    assert_eq!(app(accepted), Vec::<String>::new());
    // One the result names stays unsolved, as the value of the call would be of its type.
    let refused = "def same[S: (str, bytes)](given: int | S) -> S:\n    \
                   if isinstance(given, int):\n        raise ValueError(given)\n    return given\n\n\n\
                   print(same(3))\n";
    assert_eq!(app(refused), ["E0404"]);
}

#[test]
fn gen_02_a_union_member_a_value_takes_leaves_the_other_members_unsolved() {
    // An `int` goes to `int`, so `T` of `list[T]` is not solved from it, and a parameter
    // without constraints no argument gives is refused.
    let source = "def count[T](given: int | list[T]) -> int:\n    \
                  if isinstance(given, int):\n        return given\n    return len(given)\n\n\n\
                  print(count([1, 2]), count(3))\n";
    assert_eq!(app(source), ["E0404"]);
    // A parameter a class bounds may take an instance, and a constrained one may not.
    let source = "class Base:\n    pass\n\n\nclass Leaf(Base):\n    pass\n\n\n\
                  def kind[S: (str, bytes), B: Base](given: S | B) -> str:\n    \
                  if isinstance(given, Base):\n        return 'base'\n    return 'text'\n\n\n\
                  print(kind(Leaf()))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn exp_17_unpacked_values_widen_to_a_union_of_star_args() {
    let accepted = [
        "def total(*values: int | str) -> int:\n    return len(values)\n\n\n\
         numbers = [1, 2]\nprint(total(*numbers), total('a', *numbers))\n",
        "import os\n\nparts = ['a', 'b']\nprint(os.path.join('/', *parts), os.path.join(*parts))\n",
    ];
    for source in accepted {
        assert_eq!(app(source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn gen_17_a_protocol_parameter_outside_a_union_stands_for_its_protocol() {
    let head = "from typing import Protocol\n\n\nclass Named(Protocol):\n    def name(self) -> str: ...\n\n\n\
                class Item:\n    def name(self) -> str:\n        return 'item'\n\n\n";
    let accepted = [
        // An optional protocol parameter left out stands for the protocol.
        "def describe(count: int, given: Named | None = None) -> str:\n    \
         if given is None:\n        return str(count)\n    return given.name()\n\n\n\
         print(describe(1), describe(2, Item()))\n",
        // Two protocols in one union: a value of either keeps both, and a value of another
        // member leaves each standing for its protocol.
        "class Sized(Protocol):\n    def size(self) -> int: ...\n\n\n\
         def label(value: int | Named | Sized) -> str:\n    \
         if isinstance(value, int):\n        return str(value)\n    return 'object'\n\n\n\
         print(label(3), label(Item()))\n",
    ];
    for source in accepted {
        assert_eq!(
            app(&format!("{head}{source}")),
            Vec::<String>::new(),
            "{source}"
        );
    }
}

#[test]
fn gen_04_a_protocol_a_module_variable_holds_has_no_instances() {
    let source = "from typing import Protocol\n\n\nclass Shape(Protocol):\n    \
                  def area(self) -> int: ...\n\n\nMaker = Shape\n\n\n\
                  def make() -> None:\n    Maker()\n";
    let found = crate::common::messages(source);
    assert!(
        found.iter().any(|(code, text, _)| code == "E0401"
            && text == "`Shape` is a protocol, which has no instances; CPython raises `TypeError`"),
        "{found:?}"
    );
}

#[test]
fn gen_04_an_attribute_of_another_type_does_not_satisfy_a_read_only_property() {
    let source = "\
from typing import Protocol


class Named(Protocol):
    @property
    def name(self) -> str: ...


class Dog:
    def __init__(self) -> None:
        self.name = 5


def show(named: Named) -> None:
    print(named.name)


show(Dog())
";
    let found = crate::common::messages(source);
    assert_eq!(
        found,
        [(
            "E0404".to_owned(),
            "this call of `show` gives a Dog, which does not satisfy the protocol `Named`: its \
             `Dog.name` is an int, which the protocol's property of type str does not take"
                .to_owned(),
            "GEN-04".to_owned()
        )]
    );
}

#[test]
fn gen_04_a_method_read_through_a_protocol_value_is_bound_for_each_satisfying_class() {
    let cases = [
        // A method with one more parameter, which has a default.
        "from typing import Protocol\n\n\nclass Shape(Protocol):\n    \
         def area(self, scale: int) -> float: ...\n\n\nclass Square:\n    \
         def area(self, scale: int, extra: int = 0) -> float:\n        \
         return 1.0 * scale + extra\n\n\ndef use(shape: Shape) -> None:\n    \
         measure = shape.area\n    print(callable(measure))\n\n\nuse(Square())\n",
        // A method whose result is of a type the protocol's takes.
        "from typing import Protocol\n\n\nclass Labelled(Protocol):\n    \
         def label(self) -> object: ...\n\n\nclass Tag:\n    def label(self) -> str:\n        \
         return 'tag'\n\n\ndef use(item: Labelled) -> None:\n    read = item.label\n    \
         print(callable(read))\n\n\nuse(Tag())\n",
        // A static method with one more parameter, which has a default.
        "from typing import Protocol\n\n\nclass Maker(Protocol):\n    @staticmethod\n    \
         def make() -> float: ...\n\n\nclass Two:\n    @staticmethod\n    \
         def make(extra: int = 0) -> float:\n        return 2.0 + extra\n\n\n\
         def use(maker: Maker) -> None:\n    made = maker.make\n    print(callable(made))\n\n\n\
         use(Two())\n",
    ];
    for source in cases {
        assert_eq!(app(source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn gen_17_a_protocol_beside_a_type_parameter_no_argument_solves_stands_for_nothing() {
    let source = "from typing import Protocol\n\n\nclass Named(Protocol):\n    \
                  def name(self) -> str: ...\n\n\n\
                  def pick[T](value: T | Named | None = None) -> int:\n    return 0\n\n\n\
                  print(pick())\n";
    let found = crate::common::messages(source);
    assert!(
        found.iter().any(|(code, text, _)| code == "E0404"
            && text == "no argument of this call of `pick` gives its type parameter `T`"),
        "{found:?}"
    );
}
