//! Tests of how the checker reads `TypedDict` classes and their values: each key's type, the
//! keys a value needs, and the refusals of each use CPython's type checkers report (TYP-32).

use crate::common::{app, messages};

const CLASSES: &str = "\
from typing import NotRequired, TypedDict
import typing
import typing as t


class P(TypedDict):
    name: str
    count: NotRequired[int]


d = P(name=\"a\")
key = \"name\"
";

#[test]
fn typ_32_classes_named_through_typing_and_setdefault_are_accepted() {
    let source = format!(
        "{CLASSES}class Q(t.TypedDict):\n    x: int\n\n\n\
         class R(typing.TypedDict):\n    x: int\n\n\n\
         print(d.setdefault(\"count\", 2), Q(x=1), R(x=2))\n"
    );
    assert_eq!(app(&source), Vec::<String>::new());
}

#[test]
fn typ_32_each_use_of_a_typed_dict_its_keys_refuse_is_an_error() {
    for (source, code, message) in [
        (
            "print(d[key])\n",
            "E0404",
            "a key of `P` is named by a `str` literal",
        ),
        (
            "d[\"count\"] = \"x\"\n",
            "E0402",
            "the key 'count' of `P` takes an int",
        ),
        (
            "d[\"count\"] = missing\n",
            "E0205",
            "`missing` is not defined",
        ),
        (
            "del d[\"name\"]\n",
            "E0404",
            "the key 'name' of `P` is required, so it is not",
        ),
        (
            "d.copy(1)\n",
            "E0404",
            "`copy` takes 0 arguments, and 1 is given",
        ),
        (
            "d.pop()\n",
            "E0404",
            "`pop` takes 1 to 2 arguments, and 0 are given",
        ),
        (
            "d.pop(\"count\", default=1)\n",
            "E0404",
            "`default` of `pop` is given by position",
        ),
        (
            "d.pop(\"name\")\n",
            "E0404",
            "the key 'name' of `P` is required, so `pop`",
        ),
        (
            "d.setdefault(\"count\", \"x\")\n",
            "E0404",
            "the key 'count' of `P` takes an int",
        ),
        ("P(name=\"a\", nope=1)\n", "E0404", "`P` has no key 'nope'"),
        (
            "P(name=5)\n",
            "E0404",
            "the key 'name' of `P` takes a str, and this is an int",
        ),
        ("P(name=missing)\n", "E0205", "`missing` is not defined"),
        ("P(count=1)\n", "E0404", "`P` needs the key 'name'"),
        (
            "q: P = {\"name\": 5}\n",
            "E0404",
            "the key 'name' of `P` takes a str",
        ),
        (
            "q: P = {\"name\": \"a\", \"zzz\": 1}\n",
            "E0404",
            "`P` has no key 'zzz'",
        ),
        (
            "class S(TypedDict):\n    x: int\n    x: str\n",
            "E0408",
            "the key `x` is given again",
        ),
    ] {
        let found = messages(&format!("{CLASSES}{source}"));
        assert!(
            found
                .iter()
                .any(|(each, text, _)| each == code && text.starts_with(message)),
            "{source}: {found:?}"
        );
    }
}
