//! Classes derived from `dict` or `list` (CLS-48, CLS-49, ADR-0145): their instances are the
//! built-in, with `__missing__`, `__init__` and methods of their own, held where the built-in is
//! declared unless the class defines one of the built-in's methods again, which it may but for
//! those that read or write the items.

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
fn cls_49_a_method_that_reads_or_writes_the_items_defined_again_is_refused() {
    let cases = [
        "class T(dict[str, int]):\n    def __setitem__(self, key: str, value: int) -> None:\n        pass\n",
        "class T(dict[str, int]):\n    def __getitem__(self, key: str) -> int:\n        return 0\n",
        "class T(dict[str, int]):\n    def __contains__(self, key: object) -> bool:\n        return True\n",
        "class T(list[int]):\n    def __len__(self) -> int:\n        return 0\n",
        "class T(list[int]):\n    def __bool__(self) -> bool:\n        return True\n",
        "class T(dict[str, int]):\n    def __eq__(self, other: object) -> bool:\n        return True\n",
    ];
    for source in cases {
        let found = messages(source);
        assert!(
            found
                .iter()
                .any(|(code, _, rule)| code == "E0201" && rule == "CLS-49"),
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
fn cls_49_a_class_that_defines_a_method_of_its_base_again_is_held_only_as_itself() {
    let source = concat!(
        "from collections.abc import Iterable\n",
        "from typing import Any\n",
        "class Bag(dict[str, int]):\n",
        "    def update(self, words: list[str]) -> None:\n",
        "        for word in words:\n",
        "            self[word] = self.get(word, 0) + 1\n",
        "    def __repr__(self) -> str:\n",
        "        return 'Bag'\n",
        "class Bigger(Bag):\n",
        "    pass\n",
        "class Line(list[int]):\n",
        "    def append(self, value: int) -> None:\n",
        "        self.extend([value, value])\n",
        "    def __add__(self, other: 'Line') -> 'Line':\n",
        "        return self\n",
        "def keys(words: Iterable[str]) -> list[str]:\n",
        "    return sorted(words)\n",
        "bag = Bag()\n",
        "bag.update(['a', 'b', 'a'])\n",
        "line = Line()\n",
        "line.append(1)\n",
        "dynamic: Any = bag\n",
        "seen: object = Bigger()\n",
        "print(bag, keys(bag), dict(bag), line + line, dynamic, seen, len(line))\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
    let refused = concat!(
        "from collections.abc import Mapping\n",
        "class Bag(dict[str, int]):\n",
        "    def copy(self) -> 'Bag':\n",
        "        return Bag()\n",
        "class Bigger(Bag):\n",
        "    pass\n",
        "class Line(list[int]):\n",
        "    def __eq__(self, other: object) -> bool:\n",
        "        return True\n",
        "    def __ne__(self, other: object) -> bool:\n",
        "        return False\n",
        "def main() -> None:\n",
        "    held: dict[str, int] = Bag()\n",
        "    view: Mapping[str, int] = Bigger()\n",
        "    items: list[int] = Line()\n",
    );
    let found: Vec<String> = messages(refused)
        .into_iter()
        .map(|(code, ..)| code)
        .collect();
    assert_eq!(found, ["E0402", "E0402", "E0402"]);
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

#[test]
fn cls_48_a_class_the_program_names_list_is_a_base_of_its_own() {
    let source = concat!(
        "class list[T]:\n",
        "    def __init__(self, item: T) -> None:\n",
        "        self.item = item\n",
        "class Bag(list[int]):\n",
        "    pass\n",
        "print(Bag(3).item)\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn cls_48_a_dict_base_without_its_value_type_is_refused_once() {
    let found = messages("class Bag(dict[int]):\n    pass\n");
    assert_eq!(
        found,
        [(
            "E0408".to_owned(),
            "a `dict` annotation names the types of its keys and values, such as \
             `dict[str, int]`"
                .to_owned(),
            "TYP-06".to_owned()
        )]
    );
}

#[test]
fn a_dict_subclass_fills_itself_from_keywords_through_super_init() {
    let source = "\
class Settings(dict[str, int]):
    def __init__(self) -> None:
        super().__init__(width=1)


print(Settings())
";
    assert_eq!(app(source), Vec::<String>::new());
}
