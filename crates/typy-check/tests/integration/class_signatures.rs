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
