//! Classes derived from `dict` or `list` (CLS-48, ADR-0143): their instances are the built-in,
//! held where it is declared, with `__missing__`, `__repr__`, `__str__`, `__eq__`, `__init__`
//! and methods of their own, and no other method of the built-in defined again.

use crate::common::{app, messages};

#[test]
fn cls_48_a_class_derives_from_dict_and_from_list() {
    let source = concat!(
        "from collections.abc import Mapping\n",
        "class Tally(dict[str, int]):\n",
        "    def __init__(self, start: int) -> None:\n",
        "        super().__init__()\n",
        "        self.start = start\n",
        "    def __missing__(self, key: str) -> int:\n",
        "        return self.start\n",
        "    def __repr__(self) -> str:\n",
        "        return f'Tally({dict(self)!r})'\n",
        "    def total(self) -> int:\n",
        "        return sum(self.values()) + self['missing']\n",
        "class Stack(list[int]):\n",
        "    def top(self) -> int:\n",
        "        return self[-1]\n",
        "def size(counts: dict[str, int], view: Mapping[str, int]) -> int:\n",
        "    return len(counts) + len(view)\n",
        "tally = Tally(1)\n",
        "tally['a'] = 2\n",
        "stack = Stack([1, 2])\n",
        "stack.append(3)\n",
        "print(tally.total(), size(tally, tally), stack.top(), 'a' in tally, list(stack))\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn cls_48_a_generic_class_and_a_class_derived_from_one_derive_from_dict() {
    let source = concat!(
        "class Counts[T](dict[T, int]):\n",
        "    def __missing__(self, key: T) -> int:\n",
        "        return 0\n",
        "class Words(Counts[str]):\n",
        "    def add(self, word: str) -> None:\n",
        "        self[word] = self[word] + 1\n",
        "words = Words()\n",
        "words.add('a')\n",
        "held: dict[str, int] = words\n",
        "if isinstance(held, Words):\n",
        "    held.add('b')\n",
        "print(held, isinstance(words, dict))\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn cls_48_another_method_of_the_built_in_defined_again_is_refused() {
    let cases = [
        "class T(dict[str, int]):\n    def __setitem__(self, key: str, value: int) -> None:\n        pass\n",
        "class T(dict[str, int]):\n    def update(self) -> None:\n        pass\n",
        "class T(list[int]):\n    def append(self, value: int) -> None:\n        pass\n",
        "class T(list[int]):\n    def __len__(self) -> int:\n        return 0\n",
    ];
    for source in cases {
        let found = messages(source);
        assert!(
            found
                .iter()
                .any(|(code, _, rule)| code == "E0201" && rule == "CLS-48"),
            "{source}\n{found:?}"
        );
    }
    // Only a class derived from `dict` gives a missing key's value.
    let found = messages(
        "class T(list[int]):\n    def __missing__(self, key: int) -> int:\n        return 0\n",
    );
    assert!(found.iter().any(|(code, ..)| code == "E0201"), "{found:?}");
}

#[test]
fn cls_48_a_dict_narrows_only_to_a_class_derived_from_dict() {
    let source = concat!(
        "class Plain:\n",
        "    pass\n",
        "class Tally(dict[str, int]):\n",
        "    def total(self) -> int:\n",
        "        return sum(self.values())\n",
        "def total(value: dict[str, int] | Plain) -> int:\n",
        "    if isinstance(value, Tally):\n",
        "        return value.total()\n",
        "    if isinstance(value, Plain):\n",
        "        return 0\n",
        "    return len(value)\n",
        "print(total(Tally()), total(Plain()), total({'a': 1}))\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}
