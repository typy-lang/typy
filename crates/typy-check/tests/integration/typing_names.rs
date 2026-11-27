//! The names of `typing` and `collections.abc` a later release gives: each one an import
//! names is reported with the requirement and the release that plan it (LIB-20, LIB-24,
//! ADR-0086).

use crate::common::messages;

fn planned(name: &str, release: &str, rule: &str) -> (String, String, String) {
    (
        "E0201".to_owned(),
        format!("`{name}` is planned for TyPy {release} ({rule})"),
        rule.to_owned(),
    )
}

#[test]
fn lib_20_the_views_of_a_dict_are_types() {
    let source = concat!(
        "from collections.abc import KeysView, ValuesView, ItemsView\n",
        "def parts(keys: KeysView[str], values: ValuesView[int], items: ItemsView[str, int]) -> int:\n",
        "    return len(keys) + len(values) + len(items)\n",
        "table = {'a': 1}\n",
        "print(parts(table.keys(), table.values(), table.items()))\n",
    );
    assert_eq!(crate::common::app(source), Vec::<String>::new());
}

#[test]
fn the_names_without_an_item_type_are_planned_for_a_later_release() {
    assert_eq!(
        messages("from collections.abc import Sized, Hashable, MappingView\n"),
        [
            planned("collections.abc.Sized", "0.14", "LIB-24"),
            planned("collections.abc.Hashable", "0.14", "LIB-24"),
            planned("collections.abc.MappingView", "0.14", "LIB-24"),
        ]
    );
}

#[test]
fn a_name_neither_module_gives_is_named_with_those_it_gives() {
    let found = messages("from typing import Sized, Frobnicate\n");
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0], planned("typing.Sized", "0.14", "LIB-24"));
    assert_eq!(found[1].0, "E0425");
}

#[test]
fn lib_20_an_abstract_collection_holds_its_built_in_collections() {
    let source = concat!(
        "from collections.abc import Collection, Mapping, MutableSequence, Sequence\n",
        "from typing import AbstractSet\n",
        "def total(values: Sequence[int]) -> int:\n",
        "    return sum(values) + len(values) + values[0]\n",
        "def first(table: Mapping[str, int]) -> int:\n",
        "    return table['a']\n",
        "def grow(items: MutableSequence[int]) -> None:\n",
        "    items.append(1)\n",
        "def size(items: Collection[str]) -> int:\n",
        "    return len(items) + (1 if 'a' in items else 0)\n",
        "def count(items: AbstractSet[int]) -> int:\n",
        "    return len(items)\n",
        "print(total([1]), total((1, 2)), total(range(3)), total(b'a'), first({'a': 1}))\n",
        "print(size('abc'), size({'a'}), count({1}))\n",
    );
    assert_eq!(crate::common::app(source), Vec::<String>::new());
    let wrong = [
        "from collections.abc import Sequence\ndef f(values: Sequence) -> None:\n    pass\n",
        "from collections.abc import Mapping\ndef f(values: Mapping[str]) -> None:\n    pass\n",
    ];
    for source in wrong {
        assert_eq!(crate::common::app(source), ["E0408"], "{source}");
    }
}

#[test]
fn lib_20_a_collection_that_reads_its_items_takes_a_derived_class() {
    let shapes = "from collections.abc import MutableSequence, Reversible, Sequence\n\
                  class Shape:\n    pass\nclass Square(Shape):\n    pass\n";
    let accepted = format!(
        "{shapes}def count(items: Sequence[Shape]) -> int:\n    return len(items)\n\
         def back(items: Reversible[int]) -> list[int]:\n    return [item for item in reversed(items)]\n\
         print(count([Square()]), count((Square(), Shape())), back({{1: 'a'}}), back(range(3)))\n\
         print(isinstance([1], Sequence), isinstance({{1}}, Sequence))\n"
    );
    assert_eq!(crate::common::app(&accepted), Vec::<String>::new());
    let refused = [
        (
            "def grow(items: MutableSequence[Shape]) -> None:\n    items.append(Shape())\n\
             squares = [Square()]\ngrow(squares)\n",
            "argument `items` must be a MutableSequence[Shape], and this is a list[Square]",
        ),
        (
            "def total(items: Sequence[int]) -> int:\n    return len(items)\n\
             flags = [True]\ntotal(flags)\n",
            "argument `items` must be a Sequence[int], and this is a list[bool]",
        ),
    ];
    for (source, message) in refused {
        let found = messages(&format!("{shapes}{source}"));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1, message);
    }
}

#[test]
fn reversible_takes_sequences_and_dicts_but_not_sets() {
    let source = "from collections.abc import Reversible\n\
                  print(isinstance([1], Reversible), isinstance({1}, Reversible))\n";
    assert_eq!(messages(source), Vec::new());
}

#[test]
fn lib_20_a_collection_of_tuples_of_any_length_takes_its_built_in_collections() {
    let source = "from collections.abc import Collection, Set\n\n\n\
                  def size(items: Collection[tuple[int, int, int]]) -> int:\n    \
                  return len(items)\n\n\n\
                  def count(items: Set[tuple[int]]) -> int:\n    return len(items)\n\n\n\
                  print(size([(1, 2, 3)]), size({(4, 5, 6)}), count({(1,)}))\n";
    assert_eq!(messages(source), Vec::new());
}

#[test]
fn lib_20_a_mapping_or_an_items_view_of_other_keys_is_refused() {
    let cases = [
        (
            "from collections.abc import Mapping\n\n\n\
             def size(table: Mapping[int, int]) -> int:\n    return len(table)\n\n\n\
             table: dict[str, int] = {'a': 1}\nprint(size(table))\n",
            "argument `table` must be a Mapping[int, int], and this is a dict[str, int]",
        ),
        (
            "from collections.abc import ItemsView\n\n\n\
             def size(view: ItemsView[int, int]) -> int:\n    return len(view)\n\n\n\
             table: dict[str, int] = {'a': 1}\nprint(size(table.items()))\n",
            "argument `view` must be a ItemsView[int, int], and this is a dict_items[str, int]",
        ),
    ];
    for (source, message) in cases {
        let found = messages(source);
        assert_eq!(found.len(), 1, "{source}\n{found:?}");
        assert_eq!(
            (found[0].0.as_str(), found[0].1.as_str()),
            ("E0404", message)
        );
    }
}

#[test]
fn lib_20_a_collection_of_a_name_that_is_no_type_reports_only_the_name() {
    let found = messages(
        "from collections.abc import Sequence\n\n\ndef total(items: Sequence[Thing]) -> int:\n    \
         return 0\n",
    );
    let codes: Vec<&str> = found.iter().map(|(code, ..)| code.as_str()).collect();
    assert_eq!(codes, ["E0205"], "{found:?}");
    assert!(found[0].1.starts_with("`Thing` names no type"), "{found:?}");
}

#[test]
fn a_name_a_module_does_not_have_is_no_type() {
    let found = messages(
        "import collections.abc\n\n\n\
         def total(items: collections.abc.Optional[int]) -> int:\n    return 0\n",
    );
    assert_eq!(
        found,
        [(
            "E0205".to_owned(),
            "this annotation does not name a type".to_owned(),
            "STD-04".to_owned()
        )]
    );
}

#[test]
fn isinstance_of_an_object_and_collection_or_container_is_tested_when_the_program_runs() {
    let source = "\
from collections.abc import Collection, Container


def sized(value: object) -> bool:
    return isinstance(value, Collection)


def holds(value: object) -> bool:
    return isinstance(value, Container)


print(sized([1]), sized(1), holds({1}), holds(2.0))
";
    assert_eq!(messages(source), Vec::new());
}

#[test]
fn isinstance_of_a_set_and_iterator_is_decided_false() {
    let source = "\
from collections.abc import Iterator


def check(values: set[int]) -> bool:
    return isinstance(values, Iterator)


print(check({1}))
";
    assert_eq!(messages(source), Vec::new());
}
