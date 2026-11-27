//! The builtins that go over `Any` values: `sum`, `dict` and `reversed`, which the runtime
//! performs on the objects, and `min` and `max` of several values, which it orders (TYP-25).

use crate::common::{app, dump, messages};

#[test]
fn typ_25_sum_of_any_items_or_from_an_any_start_adds_them_through_the_runtime() {
    let source = "from typing import Any\n\n\ndef f(data: Any, start: Any) -> None:\n    \
                  items: list[Any] = [1, 2.5]\n    \
                  print(sum(data), sum(data, 1.5), sum(items), sum([1, 2], start))\n\n\n\
                  f([1, 2], 3)\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert_eq!(tree.matches("AnyCollection Sum").count(), 4, "{tree}");
}

#[test]
fn typ_25_dict_of_any_items_is_a_dict_of_any_keys_and_values() {
    let source = "from typing import Any\n\n\ndef f(data: Any) -> None:\n    \
                  table = dict(data)\n    table[1] = 'a'\n    print(table)\n\n\n\
                  f([('k', 2)])\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert!(tree.contains("AnyCollection Dict"), "{tree}");
    assert!(tree.contains("dict[Any, Any]"), "{tree}");
}

#[test]
fn typ_25_reversed_of_an_any_value_goes_over_it_through_the_runtime() {
    let source = "from typing import Any\n\n\ndef f(data: Any) -> None:\n    \
                  for item in reversed(data):\n        print(item)\n    \
                  print([item for item in reversed(data)], list(reversed(data)))\n\n\n\
                  f('ab')\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert_eq!(tree.matches("AnyCollection Reversed").count(), 3, "{tree}");
}

#[test]
fn typ_25_min_and_max_of_values_one_of_them_any_order_them_as_objects() {
    let source = "from typing import Any\n\n\ndef key(value: Any) -> Any:\n    return value\n\n\n\
                  def f(left: Any, right: Any) -> None:\n    \
                  print(min(left, right), max(left, 3), min(1.5, right, key=key))\n\n\n\
                  f(1, 2)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_any_pairs_update_a_typed_dict_and_make_one_with_keywords() {
    let source = "from typing import Any\n\n\ndef f(data: Any) -> None:\n    \
                  table: dict[str, int] = {}\n    table.update(data)\n    \
                  merged = dict(data, k=1)\n    merged[2] = 'b'\n    print(table, merged)\n\n\n\
                  f([('a', 1)])\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert!(tree.contains("AnyToContainer Dsi"), "{tree}");
}

#[test]
fn typ_25_reversed_of_an_any_value_outside_a_loop_is_refused_as_of_any_value() {
    let found = messages(
        "from typing import Any\n\n\ndef f(data: Any) -> None:\n    print(reversed(data))\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].1.contains("planned for TyPy 1.1 (LIB-45)"),
        "{found:?}"
    );
}

#[test]
fn typ_25_sum_of_any_values_adds_an_instance_through_its_class() {
    let source = "from typing import Any\n\n\nclass Money:\n    def __init__(self, cents: int) -> None:\n        \
                  self.cents = cents\n\n    def __radd__(self, other: int) -> int:\n        \
                  return other + self.cents\n\n\ndef f(data: Any) -> None:\n    print(sum(data))\n";
    assert_eq!(app(source), Vec::<String>::new());
    // The runtime reaches the class's `__radd__` through the program's adder.
    assert!(dump(source).contains("<adder>"));
}

#[test]
fn typ_25_a_source_of_any_items_other_than_the_value_is_read_into_a_list_first() {
    let source = "from typing import Any\n\n\n\
                  def f(items: list[Any], pairs: list[Any], loose: Any) -> None:\n    \
                  print(sum(reversed(items)), dict(reversed(pairs)))\n    \
                  errors: list[ValueError] = loose\n    print(errors)\n\n\n\
                  f([1, 2], [('a', 1)], [])\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert!(tree.contains("AnyCollection Sum"), "{tree}");
    assert!(tree.contains("AnyCollection Dict"), "{tree}");
}

#[test]
fn typ_25_a_start_cast_by_the_program_and_a_wrong_value_of_min_take_their_own_paths() {
    let source = "from typing import Any, cast\n\n\ndef f(data: Any, start: object) -> None:\n    \
                  print(sum(data, cast(int, start)))\n\n\nf([1], 2)\n";
    assert_eq!(app(source), Vec::<String>::new());
    let found = messages(
        "from typing import Any\n\n\ndef f(data: Any) -> None:\n    print(min(data, missing))\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0205");
}

#[test]
fn typ_25_a_loose_dict_takes_any_pairs_as_they_are() {
    let source = "from typing import Any\n\n\ndef f(data: Any) -> None:\n    \
                  loose: dict[Any, Any] = {}\n    loose.update(data)\n    print(loose)\n\n\n\
                  f([(1, 2)])\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_next_steps_the_iterator_an_any_value_holds() {
    let source = "from typing import Any\n\n\ndef f(data: Any) -> None:\n    \
                  print(next(data), next(data, None))\n\n\nf(iter([1, 2]))\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert_eq!(
        tree.matches("AnyCollection AsIterator").count(),
        2,
        "{tree}"
    );
}

#[test]
fn typ_25_a_dict_of_any_pairs_updates_a_dict_of_any_keys_and_typed_values() {
    let source = "from typing import Any\n\n\n\
                  def merge(table: dict[Any, int], extra: dict[Any, Any]) -> None:\n    \
                  table.update(extra)\n    print(table)\n\n\nmerge({1: 2}, {3: 4})\n";
    assert_eq!(app(source), Vec::<String>::new());
}
