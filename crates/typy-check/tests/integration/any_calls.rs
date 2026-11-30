//! Calls of `Any` values, through the boxed entry of the function each holds (TYP-25,
//! ADR-0128).

use crate::common::{app, dump};

#[test]
fn typ_25_an_any_value_is_called_through_the_boxed_entry_of_its_function() {
    let source = "from typing import Any\n\n\n\
                  def describe(a: int, b: str = 'x', *rest: int, key: bool = False, **extra: float) -> str:\n    \
                  return f'{a} {b} {rest} {key} {extra}'\n\n\n\
                  def f(call: Any, packed: list[Any], options: dict[str, Any]) -> None:\n    \
                  shift: Any = lambda value: value + 1\n    \
                  print(call(1, key=True), call(*packed, **options), shift(1))\n\n\n\
                  f(describe, [1], {})\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    // Each call runs the dispatcher, which passes a callee that is no built-in type to the
    // runtime (ADR-0129).
    assert_eq!(tree.matches("Call <call any>").count(), 3, "{tree}");
    assert_eq!(tree.matches("AnyCollection Call").count(), 1, "{tree}");
    // The function and the `lambda` the program makes values of each get an entry.
    assert_eq!(tree.matches("AnyBind fn").count(), 2, "{tree}");
}

#[test]
fn typ_25_a_program_that_calls_no_any_value_has_no_boxed_entries() {
    let source = "from collections.abc import Callable\n\n\n\
                  def twice(value: int) -> int:\n    return value * 2\n\n\n\
                  run: Callable[[int], int] = twice\nprint(run(2))\n";
    assert_eq!(app(source), Vec::<String>::new());
    assert!(!dump(source).contains("AnyBind"));
}

#[test]
fn typ_25_a_class_held_as_any_is_called_through_its_boxed_constructor() {
    let source = "from typing import Any\n\n\n\
                  class Point:\n    def __init__(self, x: int, *, label: str = 'p') -> None:\n        \
                  self.x = x\n        self.label = label\n\n\n\
                  class Empty:\n    kind = 'empty'\n\n\n\
                  def f(point: Any, empty: Any) -> None:\n    \
                  print(point(1, label='q').x, empty().kind)\n\n\nf(Point, Empty)\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert!(tree.contains("AnyBind fn"), "{tree}");
}

#[test]
fn typ_25_classes_called_otherwise_get_no_boxed_constructor_and_names_read_through_any() {
    let source = "from abc import ABC, abstractmethod\nfrom enum import Enum\n\
                  from typing import Any, Protocol\n\n\n\
                  class Shape(ABC):\n    @abstractmethod\n    def area(self) -> float: ...\n\n\n\
                  class Color(Enum):\n    RED = 1\n\n\n\
                  class Named(Protocol):\n    def name(self) -> str: ...\n\n\n\
                  class Box[T]:\n    def __init__(self, item: T) -> None:\n        self.item = item\n\n\n\
                  class Oops(Exception):\n    pass\n\n\n\
                  class Gauge:\n    def __init__(self) -> None:\n        self.level = 1\n\n    \
                  @property\n    def doubled(self) -> int:\n        return self.level * 2\n\n    \
                  @staticmethod\n    def unit() -> str:\n        return 'm'\n\n\n\
                  def show(value: int) -> None:\n    print(value)\n\n\n\
                  handler: Any = show\n\n\n\
                  def f(value: Any) -> None:\n    print(value.doubled, value.unit())\n    handler(1)\n\n    \
                  def inner() -> None:\n        handler(2)\n        value.unit()\n\n    inner()\n\n\n\
                  f(Gauge())\nprint(Box(1).item, Color.RED, Oops)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_a_captured_any_value_is_called_through_its_boxed_entry() {
    let source = "from typing import Any\n\n\n\
                  def twice(value: int) -> int:\n    return value * 2\n\n\n\
                  def outer(call: Any) -> None:\n    def inner() -> None:\n        print(call(2))\n\n    \
                  inner()\n\n\nouter(twice)\n";
    assert_eq!(app(source), Vec::<String>::new());
    assert!(dump(source).contains("AnyCollection Call"));
}

#[test]
fn typ_25_a_method_held_as_any_is_called_with_its_instance_or_class() {
    let source = "from collections.abc import Callable\nfrom typing import Any\n\n\n\
                  class Counter:\n    def __init__(self) -> None:\n        self.total = 0\n\n    \
                  def add(self, amount: int, *, times: int = 1) -> int:\n        \
                  self.total += amount * times\n        return self.total\n\n    \
                  @classmethod\n    def label(cls, prefix: str) -> str:\n        \
                  return prefix + cls.__name__\n\n\n\
                  def apply(step: Callable[[int], int], value: int) -> int:\n    return step(value)\n\n\n\
                  counter = Counter()\nadd: Any = counter.add\nnamed: Any = Counter.label\n\
                  later: Any = apply\nprint(add(2, times=2), named('<'), later)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_a_property_and_a_static_method_are_read_through_an_any_instance() {
    let source = concat!(
        "from typing import Any\n",
        "class C:\n",
        "    @property\n",
        "    def size(self) -> int:\n",
        "        return 3\n",
        "    @staticmethod\n",
        "    def make() -> str:\n",
        "        return 'm'\n",
        "held: Any = C()\n",
        "print(held.size, held.make())\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_enum_of_bytes_or_bool_values_held_as_any_finds_its_member_by_value() {
    for (members, value) in [
        ("ON = b'on'\n    OFF = b'off'", "b'on'"),
        ("YES = True\n    NO = False", "True"),
    ] {
        let source = format!(
            "from enum import Enum\nfrom typing import Any\n\n\n\
             class Mark(Enum):\n    {members}\n\n\n\
             def make(kind: Any) -> Any:\n    return kind({value})\n\n\nprint(make(Mark))\n"
        );
        assert_eq!(app(&source), Vec::<String>::new(), "{source}");
    }
}
