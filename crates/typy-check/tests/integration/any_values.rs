//! `typing.Any`: a value of any type, held as an `object` is, which converts to a declared
//! type through a test of its class (TYP-25, ADR-0125).

use crate::common::{app, dump, messages};

#[test]
fn typ_25_every_value_passes_as_any() {
    let source = "from typing import Any\n\n\nclass Node:\n    def __init__(self, data: Any) -> None:\n        \
                  self.data = data\n\n\ndef keep(value: Any) -> Any:\n    return value\n\n\n\
                  items: list[Any] = [1, 'a', None, 2.5, (1, 'b'), [1], Node(1)]\n\
                  table: dict[str, Any] = {'n': 1}\n\
                  print(keep(3), keep(None), keep(items), Node(keep('x')).data, table.get('n'))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_any_value_passes_to_a_type_a_test_of_its_class_decides() {
    let source = "from typing import Any\n\n\nclass Node:\n    pass\n\n\n\
                  def f(value: Any) -> None:\n    a: int = value\n    b: str | None = value\n    \
                  c: Node = value\n    d: int | str = value\n    e: object = value\n    \
                  print(a, b, c, d, e)\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(&format!("{source}\n\nf(1)\n"));
    assert!(tree.contains("Cast"), "{tree}");
}

#[test]
fn typ_25_an_any_value_does_not_pass_to_a_collection_of_items() {
    let found =
        messages("from typing import Any\n\n\ndef f(value: Any) -> list[int]:\n    return value\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0405");
}

#[test]
fn typ_25_any_needs_its_import_from_typing() {
    let found = messages("def show(value: Any) -> None:\n    pass\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0205");
}

#[test]
fn typ_25_isinstance_narrows_an_any_value() {
    let source = "from typing import Any\n\n\ndef f(value: Any) -> str:\n    \
                  if isinstance(value, str):\n        return value.upper()\n    \
                  if type(value) is int:\n        return str(value + 1)\n    return repr(value)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_operation_beyond_those_of_every_object_names_its_release() {
    let found = messages(
        "from typing import Any\n\n\ndef f(value: Any) -> None:\n    print(value.upper())\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0412");
}

#[test]
fn get_of_a_dict_whose_values_hold_none_gives_them_or_none() {
    let source = "from typing import Any\n\n\ntable: dict[str, Any] = {'n': 1}\n\
                  objects: dict[str, object] = {'n': 2}\n\
                  print(table.get('n'), table.get('x'), objects.get('n'), objects.get('x'))\n";
    assert_eq!(app(source), Vec::<String>::new());
}
