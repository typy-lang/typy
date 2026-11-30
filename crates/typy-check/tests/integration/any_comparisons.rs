//! Comparisons of collections whose item types differ by `Any`, which the runtime compares
//! item by item (TYP-25).

use crate::common::{app, messages};

#[test]
fn typ_25_collections_whose_items_differ_by_any_compare_and_order() {
    let source = "from typing import Any\n\n\n\
                  def f(loose: list[Any], numbers: list[int], row: tuple[Any, ...], \
                  ints: tuple[int, ...], open_set: set[Any], int_set: set[int], \
                  table: dict[str, Any], counts: dict[str, int], nested: list[list[Any]], \
                  rows: list[list[int]]) -> None:\n    \
                  print(loose == numbers, loose < numbers, numbers >= loose, row < ints)\n    \
                  print(open_set == int_set, open_set <= int_set, table == counts)\n    \
                  print(nested < rows, rows == nested)\n\n\n\
                  def g(keyed: dict[Any, int], counts: dict[str, int]) -> None:\n    \
                  print(keyed == counts)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_collections_of_two_other_item_types_still_do_not_compare() {
    let found = messages(
        "from typing import Any\n\n\n\
         def f(numbers: list[int], words: list[str], counts: dict[str, int], \
         sizes: dict[str, float], loose: dict[int, Any]) -> None:\n    \
         print(numbers == words, numbers < words, counts == sizes, counts == loose)\n",
    );
    let codes: Vec<&str> = found.iter().map(|(code, ..)| code.as_str()).collect();
    assert_eq!(codes, ["E0407", "E0407", "E0407", "E0407"], "{found:?}");
}
