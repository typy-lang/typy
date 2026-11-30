//! Tests of programs at the edges of what the checker reads: rarely written forms that it
//! accepts, and the codes it gives what it refuses.

use crate::common::{app, messages};

#[test]
fn rarely_written_forms_are_accepted() {
    let cases = [
        "xs = [1, 2, 3]\ndel (xs[0], xs[1])\nprint(xs)\n",
        "print(b'ab' * 2, 2 * b'ab')\n",
        "d = {1: 2}\nprint(d.keys() == d.keys(), d.items() == {(1, 2)})\n",
        "for i in range(1, 10, 0):\n    pass\n",
        "def g(x: int) -> int:\n    while True:\n        break\n    return x\n",
        "print({1: 2}.keys() | {3}, {1: 2}.items() == {1: 2}.items())\n",
        "import math\nprint(math.pi, math.tau, math.inf)\n",
        "d = [0]\nprint([0 for d[0] in range(3)])\n",
        "xs = [1, 2, 3]\ndel [xs[0], xs[1]]\nprint(xs)\n",
        "it = iter([1, None])\nprint(next(it, None))\n",
        "x = list((1, 2))\ny = set([1])\nz = dict(a=1)\nprint(x, y, z)\n",
        "print(bytes([1, 2]))\n",
        "print(dict(zip([1], [2])))\n",
        "x = None if len('a') > 0 else None\nprint(x)\n",
        "x = 2\nif 1 < x < 3:\n    print(x)\n",
        "f = open('x.txt', errors='strict')\n",
        "class Box[T]:\n    def __init__(self, v: T) -> None:\n        self.v = v\ndef f[U](x: U) -> U:\n    b: Box[int] = Box(1)\n    print(b.v)\n    return x\nprint(f(2))\n",
        "type A = int\ntype B = list[A] | dict[A, A]\nx: B = [1]\nprint(x)\n",
        "from collections.abc import Iterable\ndef f(xs: Iterable[int]) -> bool:\n    \
         return isinstance(xs, Iterable)\nprint(f([1]))\n",
        "from typing import Union\nprint(isinstance(1, Union[int, None]))\n",
    ];
    for source in cases {
        assert_eq!(app(source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn refused_forms_give_their_codes() {
    let cases: &[(&str, &str)] = &[
        ("missing()\n", "E0205"),
        ("print(round(1.5, 2, 3))\n", "E0404"),
        ("print(type(1, 2))\n", "E0404"),
        (
            "class A:\n    def __iter__(self) -> 'A':\n        return self\nfor x in A():\n    pass\n",
            "E0411",
        ),
        ("print(open('x', opener=len))\n", "E0201"),
        (
            "class B:\n    def __init__(self, n: int) -> None:\n        self.n: int = n\n        self.n: str = 'a'\n",
            "E0402",
        ),
        ("s: set[int] = set()\nt: set[str] = s\n", "E0402"),
        ("def f() -> None:\n    missing()\n", "E0205"),
        ("s: list[int] = {x for x in range(3)}\n", "E0402"),
        ("s: set[int] = [x for x in range(3)]\n", "E0402"),
        ("print(int.fromkeys([1]))\n", "E0412"),
        (
            "d: dict[int, int | None] = {}\nd.setdefault(1, default=None)\n",
            "E0404",
        ),
        ("xs = [1]\nxs.clear(1)\n", "E0404"),
        ("print(''.join([missing]))\n", "E0205"),
        ("class A:\n    pass\nprint(next(A()))\n", "E0404"),
        (
            "from collections.abc import Iterable\ndef f(xs: Iterable[int]) -> None:\n    print(xs)\nf(['a'])\n",
            "E0409",
        ),
        ("d: dict[int, int | str] = {}\nd[1] = 2.5\n", "E0402"),
        (
            "class A:\n    def __iter__(self) -> Missing:\n        return self\nfor x in A():\n    pass\n",
            "E0205",
        ),
        ("for i in range(missing):\n    pass\n", "E0205"),
        ("import math\nprint(math.sqrt(missing))\n", "E0205"),
        ("x = b'ab' * 1.5\n", "E0401"),
        ("print('%d' % \"it's\")\n", "E0427"),
        ("print('%d' % 'a\\\\b')\n", "E0427"),
        ("print(round())\n", "E0404"),
        ("s: set[Missing] = {1}\n", "E0205"),
        ("print(type(1, a=2))\n", "E0404"),
        ("class A:\n    pass\nx: A[int] = A()\n", "E0202"),
        ("x: Missing[int] = 1\n", "E0202"),
        ("def f(x: int = 1 + 1) -> int:\n    return x\n", "E0201"),
        ("from typing import Optional\nx: Optional = None\n", "E0408"),
        ("from typing import Union\ny: Union = 1\n", "E0408"),
        // Only `typing` gives `Protocol`.
        ("import math\nclass P(math.Protocol):\n    pass\n", "E0201"),
        ("print(slice(1, 2, 3, 4))\n", "E0404"),
        ("print(sorted([1], key=len(5)))\n", "E0404"),
    ];
    for (source, code) in cases {
        let found = app(source);
        assert_eq!(
            found.first().map(String::as_str),
            Some(*code),
            "{source}\n{found:?}"
        );
    }
}

#[test]
fn refused_forms_give_cpython_s_reason() {
    let cases = [
        (
            "first, *middle, last = (1, 'a')\n",
            "the starred target takes no items of this tuple, whose items differ, so its list \
             has no item type",
        ),
        (
            "class One:\n    __match_args__ = ('x',)\n    def __init__(self, x: int) -> None:\n        \
             self.x = x\nmatch One(1):\n    case One(1, 2):\n        pass\n",
            "One() accepts 1 positional sub-pattern (2 given): CPython raises `TypeError`",
        ),
    ];
    for (source, message) in cases {
        let found = messages(source);
        assert!(
            found.iter().any(|(_, text, _)| text == message),
            "{source}\n{found:?}"
        );
    }
}

#[test]
fn a_value_that_already_failed_gives_no_second_error() {
    let cases = [
        ("print(max('a'.nope(), 1, key=abs))\n", "E0412"),
        (
            "def pair(a: int, b: int = 0) -> int:\n    return a + b\n\
             print(pair(**{'a': 'a'.nope()}))\n",
            "E0412",
        ),
        (
            "class Box:\n    @property\n    def size(self) -> Missing:\n        return 1\n\
             print(Box().size())\n",
            "E0205",
        ),
    ];
    for (source, code) in cases {
        assert_eq!(app(source), [code], "{source}");
    }
}

#[test]
fn a_loop_over_values_whose_items_one_type_cannot_hold_is_refused() {
    let cases = [
        (
            "from collections.abc import Collection\n\n\n\
             def last(values: Collection[int]) -> None:\n    \
             for value in reversed(values):\n        print(value)\n",
            "E0411",
        ),
        (
            "def each(values: list[int] | list[str]) -> None:\n    \
             for value in values:\n        print(value)\n",
            "E0411",
        ),
        (
            "def both(values: tuple[int, int] | list[int]) -> None:\n    \
             for value in values:\n        print(value)\n",
            "E0411",
        ),
        (
            "print(sorted([3, 1], reverse=True, **{\"reverse\": False}))\n",
            "E0404",
        ),
    ];
    for (source, code) in cases {
        let found = messages(source);
        assert!(
            found.iter().any(|(each, ..)| each == code),
            "{source}: {found:?}"
        );
    }
}

#[test]
fn enumerate_zip_and_reversed_as_values_are_planned_with_or_without_keywords() {
    let planned = "`enumerate` outside a `for` loop, a comprehension or an iterable argument is \
                   planned for TyPy 1.0 (LIB-45)";
    for source in [
        "numbers = enumerate([7])\n",
        "numbers = enumerate([7], start=2)\n",
    ] {
        let found = messages(source);
        assert!(
            found
                .iter()
                .any(|(code, text, rule)| code == "E0201" && text == planned && rule == "LIB-45"),
            "{source}: {found:?}"
        );
    }
    for source in [
        "print(list(enumerate([7], start=2)))\n",
        "for index, value in enumerate([7], start=2):\n    print(index, value)\n",
    ] {
        assert_eq!(messages(source), Vec::new(), "{source}");
    }
}

#[test]
fn an_augmented_union_that_is_not_all_numbers_is_refused() {
    let cases = [
        "def f(step: int | str) -> None:\n    total = 1.5\n    total += step\n",
        "def f(n: int | float) -> None:\n    text = 'a'\n    text += n\n",
    ];
    for source in cases {
        assert_eq!(app(source), ["E0401"], "{source}");
    }
}

#[test]
fn an_augmented_item_of_a_list_takes_any_index() {
    let source = "items = [1, 2]\nitems[0] += 1\nitems[len(items) - 1] += 1\nprint(items)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn cast_and_isinstance_take_no_keyword_arguments() {
    let cases = [
        "from typing import cast\nprint(cast(int, value=3))\n",
        "print(isinstance(1, int, extra=2))\n",
    ];
    for source in cases {
        assert_eq!(app(source), ["E0404"], "{source}");
    }
}

#[test]
fn list_takes_one_iterable_by_position_or_none() {
    assert_eq!(
        app("made: list[int] = list()\nprint(made)\n"),
        Vec::<String>::new()
    );
    for source in ["print(list([1], [2]))\n", "print(list(iterable=[1]))\n"] {
        assert_eq!(app(source), ["E0404"], "{source}");
    }
}

#[test]
fn an_object_is_looked_for_in_a_tuple_of_objects_as_it_is() {
    let source = "def f(o: object) -> bool:\n    return o in (o, o)\n\n\nprint(f(1))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn map_takes_a_named_function_and_more_than_one_iterable() {
    let source = "def increment(value: int) -> int:\n    return value + 1\n\n\n\
                  print(list(map(increment, [1, 2])), list(map(lambda a, b: a + b, [1], [2])))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn filter_with_a_builtin_of_many_signatures_as_its_result_is_refused() {
    let found = app("print(list(filter(lambda value: print, [1])))\n");
    assert_eq!(found, ["E0203"]);
}

#[test]
fn next_with_a_variable_holding_none_as_its_default_gives_the_optional_items() {
    let source = "\
values: list[int | None] = [1, None]
it = iter(values)
nothing = None
print(next(it, nothing), next(it, nothing), next(it, nothing))
";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn bytearray_takes_text_with_its_encoding_by_keyword() {
    let source = "print(bytearray('abc', encoding='utf-8'), bytes('abc', encoding='utf-8'))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn bytearray_of_an_encoding_alone_or_of_an_undefined_source_is_refused() {
    let cases = [
        (
            "print(bytearray(encoding='utf-8'))\n",
            "E0404",
            "`bytes` of a `str` takes the text, its encoding and the errors",
        ),
        (
            "print(bytearray(missing))\n",
            "E0205",
            "`missing` is not defined",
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
fn bytearray_extend_takes_bytes_or_ints_and_reports_an_undefined_value_once() {
    let cases = [
        (
            "data = bytearray()\ndata.extend(missing)\nprint(data)\n",
            "E0205",
            "`missing` is not defined",
        ),
        (
            "data = bytearray()\ndata.extend(['a'])\nprint(data)\n",
            "E0404",
            "`iterable_of_ints` of `extend` must be a bytes, and this is a list[str]",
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
fn a_bytearray_slice_is_not_assigned_a_str() {
    let found = messages("data = bytearray(b'abc')\ndata[0:1] = 'x'\nprint(data)\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0].0.as_str(), found[0].1.as_str()),
        ("E0401", "an item of a bytearray cannot be assigned")
    );
}
