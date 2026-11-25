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
    assert_eq!(tree.matches("AnyCollection Call").count(), 3, "{tree}");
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
