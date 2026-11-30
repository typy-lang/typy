//! Overrides, protocol members and callables whose types are classes.

use crate::common::{app, messages};

#[test]
fn signatures_that_fit_their_bases_and_protocols_are_accepted() {
    let accepted = [
        "from collections.abc import Callable\nfrom typing import Protocol\n\n\n\
        class Shape(Protocol):\n    def area(self) -> float: ...\n\n\nclass Square:\n    \
        def area(self) -> float:\n        return 4.0\n\n\ndef make() -> Shape:\n    \
        return Square()\n\n\nmaker: Callable[[], Shape] = make\nprint(maker().area())\n",
        "from typing import Protocol\n\n\nclass Sized(Protocol):\n    \
        def size(self) -> int: ...\n\n\nclass Box:\n    def size(self) -> int:\n        \
        return 3\n\n\ndef total(pair: tuple[Sized, Sized]) -> int:\n    \
        return pair[0].size() + pair[1].size()\n\n\nprint(total((Box(), Box())))\n",
        "from dataclasses import dataclass\n\ntype Coordinate = int\n\n\n\
        @dataclass(frozen=True)\nclass Point:\n    at: tuple[Coordinate, Coordinate]\n\n\n\
        print(len({Point((1, 2)), Point((1, 2))}))\n",
    ];
    for source in accepted {
        assert_eq!(app(source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn a_signature_that_does_not_fit_is_refused_with_the_reason() {
    let refused = [
        (
            "class Base:\n    def pick[T](self, item: T) -> T:\n        return item\n\n\n\
            class Plain(Base):\n    def pick(self, item: int) -> int:\n        \
            return item\n\n\ndef use(base: Base) -> str:\n    return base.pick(\"a\")\n",
            "E0404",
            "`Plain.pick` takes int for `item`, which does not accept the str `Base.pick` takes",
        ),
        (
            "class Base:\n    def pick[T](self, item: T) -> T:\n        return item\n\n\n\
            class More(Base):\n    def pick[T, U](self, item: T) -> T:\n        \
            return item\n\n\ndef use(base: Base) -> int:\n    return base.pick(1)\n",
            "E0404",
            "`More.pick` overrides `Base.pick`, whose signature for int gives its type \
            parameter `U` no type, and `U` has no default",
        ),
        (
            "class Size:\n    @property\n    def value[T](self) -> int:\n        return 1\n",
            "E0404",
            "no value a call of `value` passes gives its type parameter `T`, so it takes its \
            default, and it has none",
        ),
        (
            "from collections.abc import Callable\nfrom typing import Protocol\n\n\n\
            class Shape(Protocol):\n    def area(self) -> float: ...\n\n\nclass Square:\n    \
            def area(self) -> float:\n        return 4.0\n\n\ndef make() -> Square:\n    \
            return Square()\n\n\nmaker: Callable[[], Shape] = make\nprint(maker().area())\n",
            "E0402",
            "`maker` was declared as Callable[[], Shape] and is assigned a Callable[[], \
            Square]",
        ),
        (
            "class Base:\n    def total(self, *values: int) -> int:\n        \
            return len(values)\n\n\nclass Derived(Base):\n    \
            def total(self, values: int) -> int:\n        return values\n",
            "E0404",
            "`Derived.total` takes `values` where `Base.total`, which it overrides, takes \
            `*values`",
        ),
        (
            "from typing import Protocol\n\n\nclass HasLen(Protocol):\n    \
            def __len__(self) -> int: ...\n\n\nx: HasLen = 5\n",
            "E0402",
            "`x` was declared as HasLen and is assigned an int",
        ),
        (
            "class Counter:\n    count: int\n\n\nCounter.count = 1\n",
            "E0412",
            "a type[Counter] has no attributes in TyPy",
        ),
    ];
    for (source, code, message) in refused {
        let found = messages(source);
        assert!(
            found
                .iter()
                .any(|(each, text, _)| each == code && text == message),
            "{source}\n{found:?}"
        );
    }
}

#[test]
fn cls_04_a_class_method_with_type_parameters_is_left_to_its_copies() {
    let source = "class Shape:\n    @classmethod\n    def make[T](cls, value: T) -> T:\n        \
                  return value\n\n\nclass Square(Shape):\n    @classmethod\n    \
                  def make[T](cls, value: T) -> T:\n        return value\n\n\n\
                  print(Square.make(3), Shape.make('a'))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn cls_04_a_plain_class_method_over_a_generic_one_is_left_to_its_copies() {
    let source = "class Shape:\n    @classmethod\n    def make[T](cls, value: T) -> T:\n        \
                  return value\n\n\nclass Square(Shape):\n    @classmethod\n    \
                  def make(cls, value: int) -> int:\n        return value + 1\n\n\n\
                  print(Square.make(1), Shape.make('a'))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn a_copy_or_path_method_of_another_signature_is_refused() {
    let cases = [
        (
            "class Path:\n    def __fspath__(self, other: int) -> str:\n        return 'p'\n",
            "`__fspath__` takes only `self` and returns a str or a bytes",
            "CLS-53",
        ),
        (
            "class Other:\n    pass\n\n\nclass Box:\n    def __copy__(self) -> Other:\n        \
             return Other()\n",
            "`__copy__` takes only `self` and returns the class or `Self`",
            "LIB-33",
        ),
        (
            "from typing import Any\n\n\nclass Box:\n    \
             def __deepcopy__(self, memo: dict[str, Any]) -> 'Box':\n        return self\n",
            "`__deepcopy__` takes `self` and the memo, a dict[int, Any], and returns the class \
             or `Self`",
            "LIB-33",
        ),
        (
            "from typing import Any\n\n\nclass Box:\n    \
             def __deepcopy__(self, memo: dict[int, Any]) -> int:\n        return 1\n",
            "`__deepcopy__` takes `self` and the memo, a dict[int, Any], and returns the class \
             or `Self`",
            "LIB-33",
        ),
    ];
    for (source, message, rule) in cases {
        assert_eq!(
            messages(source),
            [("E0404".to_owned(), message.to_owned(), rule.to_owned())],
            "{source}"
        );
    }
}

#[test]
fn cls_01_an_init_overload_whose_instance_is_another_class_is_refused() {
    let source = "from typing import overload\n\n\nclass Other:\n    pass\n\n\n\
                  class Box[T]:\n    @overload\n    \
                  def __init__(self: Other, item: int) -> None: ...\n    @overload\n    \
                  def __init__(self, item: str) -> None: ...\n    \
                  def __init__(self, item: int | str) -> None:\n        self.item = item\n";
    let found = messages(source);
    assert!(
        found.iter().any(|(code, text, rule)| code == "E0404"
            && text == "the first parameter of a method is the instance, a Box"
            && rule == "CLS-01"),
        "{found:?}"
    );
}

#[test]
fn cls_04_a_tuple_of_instances_of_an_unrelated_class_is_refused() {
    let source = "class A:\n    pass\n\n\nclass B:\n    pass\n\n\n\
                  def count(items: tuple[B, ...]) -> int:\n    return len(items)\n\n\n\
                  values: tuple[A, ...] = (A(),)\nprint(count(values))\n";
    let found = messages(source);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0].0.as_str(), found[0].1.as_str()),
        (
            "E0404",
            "argument `items` must be a tuple[B, ...], and this is a tuple[A, ...]"
        )
    );
}
