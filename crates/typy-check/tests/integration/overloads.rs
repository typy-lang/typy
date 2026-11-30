//! `typing.overload`: a call is checked against the first overload that takes its
//! arguments, which gives its result, and the body against every overload (TYP-29, ADR-0112).

use crate::common::{app, messages};

const DOUBLE: &str = "from typing import overload\n\n\n@overload\ndef double(value: int) -> int: ...\n\
                      @overload\ndef double(value: str) -> str: ...\n\
                      def double(value: int | str) -> int | str:\n    if isinstance(value, int):\n        \
                      return value * 2\n    return value + value\n\n\n";

#[test]
fn typ_29_a_call_takes_the_result_of_the_overload_it_matches() {
    let accepted = [
        format!("{DOUBLE}n: int = double(2)\ns: str = double('a')\nprint(n + 1, s.upper())\n"),
        // A parameter an overload leaves out takes the implementation's default.
        "from typing import overload\n\n\n@overload\ndef get(key: str) -> str | None: ...\n\
         @overload\ndef get(key: str, default: str) -> str: ...\n\
         def get(key: str, default: str | None = None) -> str | None:\n    return default\n\n\n\
         found: str = get('a', 'b')\nprint(found.upper(), get('a'))\n"
            .to_owned(),
        // A method's overloads, with the instance first.
        "from typing import overload\n\n\nclass Shelf:\n    \
         def __init__(self, items: list[int]) -> None:\n        self.items = items\n\n    \
         @overload\n    def get(self, index: int) -> int: ...\n    \
         @overload\n    def get(self, index: slice) -> list[int]: ...\n    \
         def get(self, index: int | slice) -> int | list[int]:\n        \
         if isinstance(index, int):\n            return self.items[index]\n        \
         return self.items[index]\n\n\nshelf = Shelf([1, 2])\nfirst: int = shelf.get(0)\n\
         rest: list[int] = shelf.get(slice(1, 2))\nprint(first, rest)\n"
            .to_owned(),
        // Overloads of literal types, whose body a test of the literal decides for each.
        "from typing import Literal, overload\n\n\n@overload\n\
         def read(mode: Literal['r']) -> str: ...\n@overload\n\
         def read(mode: Literal['rb']) -> bytes: ...\n\
         def read(mode: Literal['r', 'rb']) -> str | bytes:\n    if mode == 'r':\n        \
         return 'text'\n    return b'data'\n\n\ntext: str = read('r')\ndata: bytes = read('rb')\n\
         print(text, data)\n"
            .to_owned(),
        // An overload's default may be a constant, the implementation's default the value.
        "from typing import overload\n\n\n@overload\ndef pad(text: str) -> str: ...\n\
         @overload\ndef pad(text: str, width: int = 4) -> str: ...\n\
         def pad(text: str, width: int = 2) -> str:\n    return text * width\n\n\n\
         print(pad('a'), pad('b', 3))\n"
            .to_owned(),
        // A result of the implementation's union, a list among other types, is told apart.
        "from typing import overload\n\n\n@overload\ndef parts(text: str) -> list[str]: ...\n\
         @overload\ndef parts(text: int) -> int: ...\n\
         def parts(text: str | int) -> list[str] | int:\n    if isinstance(text, str):\n        \
         return text.split()\n    return text\n\n\nwords: list[str] = parts('a b')\n\
         print(words, parts(3))\n"
            .to_owned(),
        // Other decorators of the module's classes are no overloads.
        "import typing\n\n\nclass Box:\n    def __init__(self) -> None:\n        self._size = 0\n\n    \
         @property\n    def size(self) -> int:\n        return self._size\n\n    \
         @size.setter\n    def size(self, value: int) -> None:\n        self._size = value\n\n\n\
         @typing.overload\ndef same(x: int) -> int: ...\n@typing.overload\n\
         def same(x: str) -> str: ...\ndef same(x: int | str) -> int | str:\n    return x\n\n\n\
         box = Box()\nbox.size = 3\nprint(box.size, same(1))\n"
            .to_owned(),
        // `typing.overload` through the module, and an implementation whose result is
        // inferred.
        "import typing\n\n\n@typing.overload\ndef same(x: int) -> int: ...\n@typing.overload\n\
         def same(x: str) -> str: ...\ndef same(x: int | str):\n    return x\n\n\n\
         n: int = same(1)\nprint(n)\n"
            .to_owned(),
    ];
    for source in accepted {
        assert_eq!(app(&source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn typ_29_a_call_no_overload_takes_is_e0432() {
    let found = messages(&format!("{DOUBLE}print(double(1.5))\n"));
    assert!(
        found.iter().any(|(code, text, rule)| code == "E0432"
            && text == "no overload of `double` takes these arguments"
            && rule == "TYP-29"),
        "{found:?}"
    );
}

#[test]
fn typ_29_the_body_is_checked_against_every_overload() {
    let found = messages(
        "from typing import overload\n\n\n@overload\ndef half(value: int) -> int: ...\n\
         @overload\ndef half(value: float) -> float: ...\n\
         def half(value: int | float) -> int | float:\n    return value / 2\n",
    );
    let codes: Vec<&str> = found.iter().map(|(code, ..)| code.as_str()).collect();
    assert_eq!(codes, ["E0405"], "{found:?}");
}

#[test]
fn typ_29_an_overload_its_implementation_does_not_take_is_e0432() {
    let cases = [
        (
            "from typing import overload\n\n\n@overload\ndef f(a: int) -> int: ...\n\
             @overload\ndef f(a: int, b: int) -> int: ...\ndef f(a: int) -> int:\n    return a\n",
            "overload 2 of `f` does not fit its implementation: the implementation has no \
             parameter `b` in that place",
        ),
        (
            "from typing import overload\n\n\n@overload\ndef f(a: int) -> int: ...\n\
             @overload\ndef f(a: str) -> int: ...\ndef f(a: int, b: int) -> int:\n    return a\n",
            "overload 1 of `f` does not fit its implementation: it leaves out `b`, which has no \
             default in the implementation",
        ),
        (
            "from typing import overload\n\n\n@overload\ndef f(a: str) -> int: ...\n\
             @overload\ndef f(a: int) -> int: ...\ndef f(a: int) -> int:\n    return a\n",
            "overload 1 of `f` does not fit its implementation: its `a: str` is not held by the \
             implementation's `a: int`",
        ),
        (
            "from typing import overload\n\n\n@overload\ndef f(a: int) -> str: ...\n\
             @overload\ndef f(a: int, b: int = ...) -> int: ...\n\
             def f(a: int, b: int = 0) -> int:\n    return a\n",
            "overload 1 of `f` does not fit its implementation: its result, str, is not one the \
             implementation's int holds",
        ),
        (
            "from typing import overload\n\n\n@overload\ndef f(a: int, b: int = ...) -> int: ...\n\
             @overload\ndef f(a: str) -> int: ...\ndef f(a: int | str, b: int) -> int:\n    \
             return b\n",
            "overload 1 of `f` does not fit its implementation: a call may leave out `b`, which \
             has no default in the implementation",
        ),
        (
            "from typing import overload\n\n\n@overload\ndef f(a: int) -> int: ...\n\
             @overload\ndef f(a: str, /) -> int: ...\ndef f(a: int | str, /) -> int:\n    \
             return 1\n",
            "overload 1 of `f` does not fit its implementation: it passes `a` otherwise than \
             the implementation does",
        ),
        (
            "from typing import overload\n\n\n@overload\ndef f(a: int, b: int = ..., /) -> int: \
             ...\ndef f(*values: int) -> int:\n    return 0\n",
            "overload 1 of `f` does not fit its implementation: a call may leave out `b`, which \
             has no default in the implementation",
        ),
        (
            "from typing import overload\n\n\n@overload\ndef f(a: int) -> list[int]: ...\n\
             @overload\ndef f(a: str) -> list[str]: ...\n\
             def f(a: int | str) -> list[int] | list[str]:\n    return []\n",
            "overload 1 of `f` does not fit its implementation: no test tells its result, \
             list[int], from the implementation's others when the program runs",
        ),
    ];
    for (source, message) in cases {
        let found = messages(source);
        assert!(
            found
                .iter()
                .any(|(code, text, rule)| code == "E0432" && text == message && rule == "TYP-29"),
            "{source}\n{found:?}"
        );
    }
}

#[test]
fn typ_29_overloads_without_an_implementation_are_e0432() {
    let cases = [
        "from typing import overload\n\n\n@overload\ndef f(a: int) -> int: ...\n",
        "from typing import overload\n\n\n@overload\ndef f(a: int) -> int: ...\nx = 1\n",
        "from typing import overload\n\n\n@overload\ndef f(a: int) -> int: ...\n@overload\n\
         def g(a: int) -> int: ...\ndef g(a: int) -> int:\n    return a\n",
        "from typing import overload\n\n\n@overload\ndef f(a: int) -> int: ...\n\
         def g(a: int) -> int:\n    return a\n",
    ];
    for source in cases {
        let found = messages(source);
        assert!(
            found.iter().any(|(code, text, _)| code == "E0432"
                && text == "the overloads of `f` have no implementation"),
            "{source}\n{found:?}"
        );
    }
}

#[test]
fn typ_35_overloads_of_each_form_are_accepted() {
    let cases = [
        "from typing import overload\n\n\nclass C:\n    @overload\n    @staticmethod\n    \
         def f(a: int) -> int: ...\n    @staticmethod\n    def f(a: int) -> int:\n        \
         return a\n",
        "from typing import overload\n\n\nclass C:\n    @overload\n    \
         def __add__(self, a: int) -> int: ...\n    def __add__(self, a: int) -> int:\n        \
         return a\n",
        "from typing import overload\n\n\ndef outer() -> None:\n    @overload\n    \
         def f(a: int) -> int: ...\n    def f(a: int) -> int:\n        return a\n",
        "from typing import overload\n\n\n@overload\ndef f[T](a: T) -> T: ...\n\
         def f[T](a: T) -> T:\n    return a\n\n\nprint(f(1))\n",
        "from typing import overload\n\n\nclass Box[T]:\n    def __init__(self, item: T) -> None:\n        \
         self.item = item\n\n    @overload\n    def get(self, a: int) -> T: ...\n    \
         def get(self, a: int) -> T:\n        return self.item\n",
        "from typing import overload\n\n\nclass A:\n    @overload\n    \
         def get(self, a: int) -> int: ...\n    def get(self, a: int) -> int:\n        \
         return a\n\n\nclass B(A):\n    def get(self, a: int) -> int:\n        return a\n",
        "from typing import overload\n\n\n@overload\ndef f(a: int) -> int: ...\n\
         def f(a: int) -> int:\n    return a\n\n\nargs = (1,)\nprint(f(*args), f(*args))\n",
        "from typing import overload\n\n\ndef outer() -> int:\n    @overload\n    \
         def f[T](a: list[T], b: None = None) -> T: ...\n    @overload\n    \
         def f[T](a: list[T], b: int) -> T: ...\n    \
         def f[T](a: list[T], b: int | None = None) -> T:\n        return a[0]\n    \
         return f([1]) + f([2], 0)\n",
    ];
    for source in cases {
        let found = messages(source);
        assert!(found.is_empty(), "{source}\n{found:?}");
    }
}

#[test]
fn typ_35_each_overload_runs_a_copy_with_its_own_parameter_types() {
    let source = concat!(
        "from collections.abc import Callable, Sequence\n",
        "from typing import overload\n",
        "@overload\n",
        "def big[T](a: Sequence[T], *, key: None = None) -> T: ...\n",
        "@overload\n",
        "def big[T, K](a: Sequence[T], *, key: Callable[[T], K]) -> T: ...\n",
        "def big[T, K](a: Sequence[T], *, key: Callable[[T], K] | None = None) -> T:\n",
        "    if key is None:\n",
        "        return max(a)\n",
        "    return max(a, key=key)\n",
        "def bigger[T](a: list[T]) -> T:\n",
        "    return big(a)\n",
        "class Point:\n",
        "    def __init__(self, x: int) -> None:\n",
        "        self.x = x\n",
        "print(big([1, 2]), big((3, 4), key=None), bigger([5]))\n",
        "print(big([Point(1)], key=lambda point: point.x).x)\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_29_a_positional_only_overload_parameter_is_taken_by_its_place() {
    let source = concat!(
        "from typing import overload\n",
        "@overload\n",
        "def total(a: int, /) -> int: ...\n",
        "@overload\n",
        "def total(a: int, b: int, /, *, scale: int = 1) -> int: ...\n",
        "@overload\n",
        "def total(a: str, b: str, /) -> str: ...\n",
        "def total(*values: int | str, scale: int = 1) -> int | str:\n",
        "    if isinstance(values[0], str):\n",
        "        return ''.join(str(value) for value in values)\n",
        "    return sum(value for value in values if isinstance(value, int)) * scale\n",
        "@overload\n",
        "def pick(first: int, /) -> int: ...\n",
        "@overload\n",
        "def pick(first: str, /) -> str: ...\n",
        "def pick(item: int | str) -> int | str:\n",
        "    return item\n",
        "given = (3, 4)\n",
        "a: int = total(1) + total(2, 3, scale=2) + total(*given) + pick(5)\n",
        "b: str = total('a', 'b') + pick('x')\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_35_an_init_overload_names_the_copy_its_calls_make() {
    let source = concat!(
        "from typing import Any, overload\n",
        "class Pairs[T]:\n",
        "    @overload\n",
        "    def __init__[A](self: 'Pairs[tuple[A]]', first: list[A], /) -> None: ...\n",
        "    @overload\n",
        "    def __init__[A, B](\n",
        "        self: 'Pairs[tuple[A, B]]', first: list[A], second: list[B], /\n",
        "    ) -> None: ...\n",
        "    def __init__(self, *lists: Any) -> None:\n",
        "        self.count = len(lists)\n",
        "class Grid[T]:\n",
        "    @overload\n",
        "    def __init__[A](self: 'Grid[A]', first: list[A], /) -> None: ...\n",
        "    @overload\n",
        "    def __init__(self: 'Grid[int]') -> None: ...\n",
        "    @overload\n",
        "    def __init__(self: 'Grid[T]', first: T, second: T, /) -> None: ...\n",
        "    def __init__(self, *rows: Any) -> None:\n",
        "        self.rows = len(rows)\n",
        "one: Pairs[tuple[int]] = Pairs([1])\n",
        "two: Pairs[tuple[int, str]] = Pairs([1], ['x'])\n",
        "empty: Grid[int] = Grid()\n",
        "words: Grid[str] = Grid(['a'])\n",
        "floats: Grid[float] = Grid(1.5, 2.5)\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_29_a_call_of_a_class_is_checked_against_its_init_overloads() {
    let cases = [
        concat!(
            "from typing import overload\n",
            "class Plain:\n",
            "    @overload\n",
            "    def __init__(self, size: int) -> None: ...\n",
            "    @overload\n",
            "    def __init__(self, size: str) -> None: ...\n",
            "    def __init__(self, size: int | str | float) -> None:\n",
            "        self.size = size\n",
            "Plain(2.5)\n",
        ),
        concat!(
            "from typing import overload\n",
            "class Box[T]:\n",
            "    @overload\n",
            "    def __init__(self, item: T) -> None: ...\n",
            "    @overload\n",
            "    def __init__(self, item: T, times: int) -> None: ...\n",
            "    def __init__(self, item: T, times: int | str = 1) -> None:\n",
            "        self.item = item\n",
            "Box('a', 'x')\n",
        ),
    ];
    for source in cases {
        let found = messages(source);
        assert!(
            found
                .iter()
                .any(|(code, text, _)| code == "E0432" && text.starts_with("no overload of")),
            "{source}\n{found:?}"
        );
    }
    // Only an overload of `__init__` names a copy of its class with `self`.
    let found = messages(concat!(
        "class Box[T]:\n",
        "    def __init__(self, item: T) -> None:\n",
        "        self.item = item\n",
        "    def get(self: 'Box[int]') -> int:\n",
        "        return 1\n",
    ));
    assert!(found.iter().any(|(code, ..)| code == "E0404"), "{found:?}");
}

#[test]
fn typ_29_keyword_only_and_variadic_overload_parameters_fit() {
    let source = concat!(
        "from typing import Any, overload\n",
        "@overload\n",
        "def f(*, step: int) -> int: ...\n",
        "@overload\n",
        "def f(start: int, step: int) -> int: ...\n",
        "def f(start: int = 0, step: int = 1) -> int:\n",
        "    return start + step\n",
        "@overload\n",
        "def g(*values: int) -> int: ...\n",
        "@overload\n",
        "def g(*values: str) -> str: ...\n",
        "def g(*values: Any) -> Any:\n",
        "    return values[0]\n",
        "a: int = f(step=2) + f(1, 2) + g(1, 2)\n",
        "b: str = g('a')\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_35_a_constructor_overload_solves_the_class_with_its_own_parameters() {
    let source = concat!(
        "from collections.abc import Callable\n",
        "from typing import Any, overload\n",
        "class Keep[T]:\n",
        "    @overload\n",
        "    def __init__[R](self, predicate: Callable[[T], R], items: list[T]) -> None: ...\n",
        "    def __init__(self, predicate: Any, items: list[T]) -> None:\n",
        "        self.items = [item for item in items if predicate(item)]\n",
        "kept: Keep[int] = Keep(lambda x: x > 1, [1, 2])\n",
        "sized: Keep[str] = Keep(len, ['', 'a'])\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_35_a_nested_overload_its_implementation_does_not_take_is_refused() {
    let source = concat!(
        "from typing import overload\n",
        "def outer() -> None:\n",
        "    @overload\n",
        "    def f(a: str) -> str: ...\n",
        "    def f(a: int) -> int:\n",
        "        return a\n",
    );
    let found = messages(source);
    assert!(
        found
            .iter()
            .any(|(code, text, _)| code == "E0432" && text.starts_with("overload 1 of `f`")),
        "{found:?}"
    );
}

#[test]
fn typ_35_an_overload_with_another_decorator_is_refused() {
    let source = concat!(
        "from typing import overload\n",
        "def logged(f: object) -> object:\n",
        "    return f\n",
        "@overload\n",
        "@logged\n",
        "def f(a: int) -> int: ...\n",
        "def f(a: int) -> int:\n",
        "    return a\n",
    );
    let found = messages(source);
    assert!(
        found
            .iter()
            .any(|(code, _, rule)| code == "E0404" && rule == "TYP-35"),
        "{found:?}"
    );
}

#[test]
fn typ_29_overload_is_no_value_and_no_type() {
    let found = messages("from typing import overload\n\nx = overload\n");
    assert_eq!(found[0].0, "E0202", "{found:?}");
    let found = messages("from typing import overload\n\nx: overload = 1\n");
    assert_eq!(found[0].0, "E0408", "{found:?}");
}

#[test]
fn typ_29_an_error_of_the_body_is_reported_once() {
    let found = messages(
        "from typing import overload\n\n\n@overload\ndef f(a: int) -> int: ...\n\
         @overload\ndef f(a: str) -> str: ...\ndef f(a: int | str) -> int | str:\n    \
         print(missing)\n    return a\n",
    );
    let codes: Vec<&str> = found.iter().map(|(code, ..)| code.as_str()).collect();
    assert_eq!(codes, ["E0205"], "{found:?}");
}

#[test]
fn typ_29_an_overloaded_body_may_hold_nested_functions() {
    let source = "from typing import overload\n\n\n@overload\ndef twice(a: int) -> int: ...\n\
                  @overload\ndef twice(a: str) -> str: ...\n\
                  def twice(a: int | str) -> int | str:\n    def again() -> int | str:\n        \
                  return a\n\n    if isinstance(a, int):\n        return a * 2\n    \
                  return a + a\n\n\nprint(twice(2), twice('b'))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_29_a_call_skips_an_overload_that_does_not_fit() {
    let found = messages(
        "from typing import overload\n\n\n@overload\ndef f(a: str) -> int: ...\n\
         @overload\ndef f(a: int) -> int: ...\ndef f(a: int) -> int:\n    return a\n\n\n\
         print(f(1))\n",
    );
    let codes: Vec<&str> = found.iter().map(|(code, ..)| code.as_str()).collect();
    assert_eq!(codes, ["E0432"], "{found:?}");
}

#[test]
fn typ_25_an_any_value_more_than_one_overload_takes_runs_the_implementation() {
    let head = "from typing import Any, overload\n\n\ndef held(x: Any) -> Any:\n    return x\n\n\n";
    let accepted = [
        // Two overloads take it: the implementation runs, and the call gives `Any`.
        "@overload\ndef double(value: int) -> int: ...\n@overload\ndef double(value: str) -> str: ...\n\
         def double(value: int | str) -> int | str:\n    if isinstance(value, int):\n        \
         return value * 2\n    return value + value\n\n\nprint(double(held('a')).upper())\n",
        // One takes it, as the other needs another argument: that overload's result.
        "@overload\ndef pad(text: str) -> str: ...\n@overload\ndef pad(text: str, width: int) -> str: ...\n\
         def pad(text: str, width: int = 2) -> str:\n    return text * width\n\n\n\
         print(pad(held('a')).upper())\n",
        // A container held as `Any` that two overloads take.
        "@overload\ndef first(items: list[int]) -> int: ...\n@overload\ndef first(items: str) -> str: ...\n\
         def first(items: list[int] | str) -> int | str:\n    return items[0]\n\n\n\
         print(first(held([1, 2])))\n",
        // A generic implementation runs as the first overload's copy.
        "@overload\ndef same[T](value: T, tag: int) -> T: ...\n@overload\ndef same[T](value: T, tag: str) -> T: ...\n\
         def same[T](value: T, tag: int | str) -> T:\n    return value\n\n\nprint(same(1, held(2)))\n",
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
fn typ_29_an_inferred_implementation_keeps_a_variable_a_nested_function_assigns() {
    // The implementation's result is inferred first, by a look at its body that also checks
    // it against each overload; the nested function assigns `calls` in each check.
    let source = "from typing import overload\n\n\n@overload\ndef twice(value: int) -> int: ...\n\
                  @overload\ndef twice(value: str) -> str: ...\n\
                  def twice(value: int | str):\n    calls = 0\n\n    def count() -> None:\n        \
                  nonlocal calls\n        calls += 1\n\n    count()\n    return value * 2\n\n\n\
                  print(twice(2), twice('a'))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_35_a_call_only_an_overload_the_generic_implementation_lacks_takes_is_e0432() {
    let found = messages(
        "from typing import overload\n\n\n@overload\ndef pick[T](value: T) -> T: ...\n\
         @overload\ndef pick[T](value: T, other: T) -> T: ...\n\
         def pick[T](value: T) -> T:\n    return value\n\n\nprint(pick(1, 2))\n",
    );
    let messages: Vec<&str> = found.iter().map(|(_, text, _)| text.as_str()).collect();
    assert_eq!(
        messages,
        [
            "overload 2 of `pick` does not fit its implementation: the implementation has no \
             parameter `other` in that place",
            "no overload of `pick` takes these arguments",
        ]
    );
}

#[test]
fn typ_29_an_overload_result_a_test_cannot_tell_from_a_base_of_its_member_is_e0432() {
    let source = "from typing import overload\n\n\nclass Base:\n    pass\n\n\n\
                  class Derived(Base):\n    pass\n\n\n\
                  @overload\ndef make(flag: int) -> Derived | list[int]: ...\n\
                  @overload\ndef make(flag: str) -> list[int]: ...\n\
                  def make(flag: int | str) -> Base | list[int]:\n    return [1]\n\n\n\
                  print(make(1))\n";
    let found = messages(source);
    assert!(
        found.iter().any(|(code, text, _)| code == "E0432"
            && text
                == "overload 1 of `make` does not fit its implementation: no test tells its \
                    result, Derived | list[int], from the implementation's others when the \
                    program runs"),
        "{found:?}"
    );
}
