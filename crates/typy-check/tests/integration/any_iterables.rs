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
fn typ_25_the_sources_of_pairs_and_loops_not_yet_taken_name_their_release() {
    let found = messages(
        "from typing import Any\n\n\ndef f(data: Any) -> None:\n    \
         table: dict[str, int] = {}\n    table.update(data)\n    print(dict(data, k=1))\n    \
         print(reversed(data))\n",
    );
    let codes: Vec<&str> = found.iter().map(|(code, ..)| code.as_str()).collect();
    assert_eq!(codes, ["E0201", "E0201", "E0201"], "{found:?}");
    assert!(
        found[0].1.contains("planned for TyPy 0.13 (TYP-25)"),
        "{found:?}"
    );
    assert!(
        found[2].1.contains("planned for after TyPy 1.0"),
        "{found:?}"
    );
}

#[test]
fn typ_25_sum_of_any_values_waits_for_a_class_that_defines_addition() {
    let found = messages(
        "from typing import Any\n\n\nclass Money:\n    def __init__(self, cents: int) -> None:\n        \
         self.cents = cents\n\n    def __radd__(self, other: int) -> int:\n        \
         return other + self.cents\n\n\ndef f(data: Any) -> None:\n    print(sum(data))\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0201");
    assert!(found[0].1.contains("`__add__` or `__radd__`"), "{found:?}");
}
