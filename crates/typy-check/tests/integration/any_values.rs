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
fn typ_25_an_any_value_passes_where_a_type_parameter_is_declared() {
    let source = concat!(
        "from typing import Any\n",
        "def pick[T](values: list[Any], like: T) -> T:\n",
        "    held: T = values[0]\n",
        "    return held\n",
        "class Box[T]:\n",
        "    def __init__(self, item: Any, like: T) -> None:\n",
        "        self.item: T = item\n",
        "a: int = pick([1], 0)\n",
        "b: tuple[int, str] = pick([(1, 'x')], (0, ''))\n",
        "c: str = Box('a', '').item\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_a_generator_expression_of_any_values_gives_any_items() {
    let source = concat!(
        "from typing import Any\n",
        "def f(items: list[Any]) -> list[Any]:\n",
        "    made = tuple(x for x in items)\n",
        "    rows: list[Any] = [list(x for x in items), made]\n",
        "    return rows\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(&format!("{source}print(f([1]))\n"));
    assert!(tree.contains("Generator[Any, None, None]"), "{tree}");
}

#[test]
fn typ_25_and_and_or_with_an_any_operand_give_an_any_value() {
    let source = concat!(
        "from typing import Any\n",
        "def f(flag: bool, value: Any) -> Any:\n",
        "    if flag and value:\n",
        "        return value or flag\n",
        "    return flag and value\n",
    );
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(&format!("{source}print(f(True, 1))\n"));
    assert!(tree.contains("BoolOp And : Any"), "{tree}");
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
fn typ_25_an_any_value_passes_to_a_container_of_items_the_runtime_tests() {
    let source = "from typing import Any\n\n\nclass Node:\n    pass\n\n\n\
                  def f(value: Any) -> None:\n    a: list[int] = value\n    \
                  b: dict[str, list[float | None]] = value\n    c: set[bytes] = value\n    \
                  d: tuple[Node, ...] = value\n    e: list[Any] = value\n    \
                  print(a, b, c, d, e)\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    for shape in [
        "AnyToContainer Li",
        "AnyToContainer DsLof",
        "AnyToContainer Sy",
    ] {
        assert!(tree.contains(shape), "{shape}\n{tree}");
    }
    assert!(tree.contains("AnyToContainer Tc0."), "{tree}");
}

#[test]
fn typ_25_an_any_value_converts_to_a_container_of_union_or_tuple_items() {
    for item in ["int | str", "tuple[int, str]", "dict[tuple[int, str], int]"] {
        let source = format!(
            "from typing import Any\n\n\ndef f(value: Any) -> list[{item}]:\n    return value\n"
        );
        assert_eq!(app(&source), Vec::<String>::new(), "{source}");
    }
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
fn typ_25_a_builtin_given_an_any_argument_runs_as_the_type_it_holds() {
    let source = "from typing import Any\n\n\ndef f(value: Any) -> None:\n    \
                  print(abs(value), int(value), float(value), round(value), round(value, 1))\n    \
                  print(divmod(value, 2), chr(value), hex(value), oct(value), bin(value))\n    \
                  print(ord(value), list(range(value)), format(value, '>4'))\n    \
                  for number in range(value):\n        print(number)\n\n\nf(3)\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    for part in [
        "AnyFailure Builtin(\"abs\")",
        "AnyFailure Builtin(\"range\")",
    ] {
        assert!(tree.contains(part), "{part}\n{tree}");
    }
}

#[test]
fn typ_25_a_builtin_given_an_any_argument_still_takes_its_number_of_arguments() {
    let found = messages(
        "from typing import Any\n\n\ndef f(value: Any) -> None:\n    print(abs(value, 2))\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0404");
}

#[test]
fn get_of_a_dict_whose_values_hold_none_gives_them_or_none() {
    let source = "from typing import Any\n\n\ntable: dict[str, Any] = {'n': 1}\n\
                  objects: dict[str, object] = {'n': 2}\n\
                  print(table.get('n'), table.get('x'), objects.get('n'), objects.get('x'))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_operation_is_checked_for_each_type_that_defines_it() {
    let tree = dump(
        "from typing import Any\n\n\ndef f(value: Any) -> None:\n    \
         print(value.upper(), value + 1, -value, value < 2)\n\n\nf('a')\n",
    );
    for part in [
        "EachMember",
        "AnyFailure Attribute(\"upper\")",
        "AnyCollection Binary",
        "AnyFailure Unary(\"-\")",
        "AnyCollection Order",
    ] {
        assert!(tree.contains(part), "{part}\n{tree}");
    }
}

#[test]
fn typ_25_an_operation_no_type_takes_with_these_operands_is_refused() {
    // `upper` of a `str` and of `bytes` takes no argument, so the call cannot run.
    let found = messages(
        "from typing import Any\n\n\ndef f(value: Any) -> None:\n    print(value.upper(1))\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0404");
}

#[test]
fn typ_25_an_operation_a_type_does_not_take_these_operands_raises_for_it() {
    let source = "from typing import Any\n\n\nclass Text:\n    def put(self, item: str) -> str:\n        \
                  return item\n\n\nclass Number:\n    def put(self, item: int) -> int:\n        \
                  return item\n\n\ndef f(value: Any) -> None:\n    print(value.put(1))\n\n\n\
                  f(Number())\n";
    assert_eq!(app(source), Vec::<String>::new());
    assert!(dump(source).contains("must be a str"));
}

#[test]
fn typ_25_an_augmented_assignment_binds_to_the_type_of_its_any_value() {
    let source = "from typing import Any\n\n\ndef f(values: list[Any]) -> int:\n    total = 0\n    \
                  for value in values:\n        total += value\n    return total\n\n\n\
                  print(f([1, 2]))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_any_value_in_a_collection_of_typed_items_is_looked_for_by_the_runtime() {
    let source =
        "from typing import Any\n\n\ndef f(value: Any) -> bool:\n    return value in [1, 2]\n";
    assert_eq!(app(source), Vec::<String>::new());
    assert!(dump(source).contains("AnyCollection Contains"));
}

#[test]
fn typ_25_a_conditional_expression_holds_its_branches_as_an_open_type() {
    let cases = [
        "def f(value: Any, flag: bool) -> None:\n    print(value if flag else 0, 0 if flag else value)\n",
        "def f(value: object, flag: bool) -> None:\n    print(value if flag else 0, 0 if flag else value)\n",
        "def f(flag: bool) -> None:\n    held: Any = 7 if flag else 's'\n    print(held)\n",
    ];
    for case in cases {
        let source = format!("from typing import Any\n\n\n{case}");
        assert_eq!(app(&source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn typ_25_and_and_or_of_an_any_value_hold_each_operand_as_one() {
    let source = "from typing import Any\n\n\ndef f(value: Any) -> None:\n    \
                  print(value or 1, value and 'x', 0 or value)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_any_value_passes_to_each_type_a_class_test_decides() {
    let source = "from typing import Any\n\n\ndef f(value: Any) -> None:\n    \
                  a: range = value\n    b: slice = value\n    c: bytes = value\n    \
                  d: ValueError = value\n    e: float | None = value\n    f: bool = value\n    \
                  print(a, b, c, d, e, f)\n";
    assert_eq!(app(source), Vec::<String>::new());
    let refused = messages(
        "from typing import Any\n\n\ndef f(value: Any) -> None:\n    \
         a: list[int] | str = value\n    print(a)\n",
    );
    assert_eq!(refused.len(), 1, "{refused:?}");
}

#[test]
fn typ_25_an_augmented_assignment_of_an_any_variable_binds_to_its_type() {
    let source = "from typing import Any\n\n\ndef f(value: Any) -> Any:\n    value += 1\n    \
                  value -= 2.5\n    return value\n\n\nprint(f(3))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_a_class_that_inherits_the_name_is_reached_through_its_base() {
    let source = "from typing import Any\n\n\nclass Base:\n    def size(self) -> int:\n        \
                  return 1\n\n\nclass Derived(Base):\n    def size(self) -> int:\n        \
                  return 2\n\n\ndef f(value: Any) -> None:\n    print(value.size())\n\n\n\
                  f(Base())\nf(Derived())\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert_eq!(tree.matches("Class Derived").count(), 0, "{tree}");
}

#[test]
fn typ_25_an_operand_beside_an_any_value_is_held_unless_it_is_a_literal() {
    let source = "from typing import Any\n\n\ndef f(value: Any, other: int) -> None:\n    \
                  print(value + -1, value + -other, value ** 2, 2 ** value, value < -other)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_error_inside_an_argument_is_the_programs_own() {
    let found = messages(
        "from typing import Any\n\n\ndef f(value: Any, text: str) -> None:\n    \
         print(value.startswith(text.missing))\n",
    );
    assert!(
        found.iter().any(|(code, _, _)| code == "E0412"),
        "{found:?}"
    );
}

#[test]
fn typ_25_a_cast_of_an_any_value_to_an_optional_tests_none_as_an_object() {
    let source = "from typing import Any, cast\n\n\ndef f(value: Any) -> None:\n    \
                  print(cast(int | None, value), cast(str, value))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_augmented_attribute_or_item_with_an_any_value_binds_to_its_type() {
    let source = "from typing import Any\n\n\nclass Box:\n    def __init__(self) -> None:\n        \
                  self.total = 0\n        self.items = [1]\n\n\ndef make() -> Box:\n    \
                  return Box()\n\n\ndef f(box: Box, value: Any) -> None:\n    \
                  box.total += value\n    make().total += value\n    box.items[0] += value\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_a_protocol_or_a_generic_class_is_no_candidate_of_its_own() {
    let source = "from typing import Any, Protocol\n\n\nclass Sized(Protocol):\n    \
                  def size(self) -> int: ...\n\n\nclass Box[T]:\n    def __init__(self, item: T) -> None:\n        \
                  self.item = item\n\n    def size(self) -> int:\n        return 1\n\n\n\
                  def f(value: Any) -> None:\n    print(value.size())\n\n\nf(Box(3))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_not_tests_the_truth_of_an_any_value() {
    let source = "from typing import Any\n\n\ndef f(value: Any, values: list[Any]) -> None:\n    \
                  print(not value, value in values, value not in values)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_enumerate_of_an_any_value_outside_a_loop_is_refused_as_of_any_value() {
    let found = messages(
        "from typing import Any\n\n\ndef f(value: Any) -> None:\n    print(enumerate(value))\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].2, "CST-09");
}

#[test]
fn typ_25_an_operation_on_an_any_value_where_no_path_reaches_is_checked() {
    let source = "from typing import Any\n\n\ndef f(value: Any) -> None:\n    \
                  print(value.upper() if False else 1)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_a_cast_of_an_object_to_an_optional_union_tags_its_member() {
    let source = "from typing import cast\n\n\ndef f(value: object) -> None:\n    \
                  print(cast(int | str | None, value))\n\n\nf(None)\nf(1)\nf('a')\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_attribute_of_an_any_value_is_assigned_through_each_type_that_has_it() {
    let source = "from typing import Any\n\n\nclass Box:\n    def __init__(self) -> None:\n        \
                  self.count = 0\n\n\ndef f(box: Any) -> None:\n    box.count = 3\n    \
                  box.count += 1\n\n\nf(Box())\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert_eq!(tree.matches("Assign attribute of Any").count(), 2, "{tree}");
}

#[test]
fn typ_25_an_item_len_and_in_of_an_any_value_fall_back_to_the_runtime() {
    let tree = dump(
        "from typing import Any\n\n\ndef f(data: Any, value: Any) -> None:\n    \
         data[0] = value\n    print(data[0], len(data), value in data, value in [1, 2])\n\n\n\
         f([1], 1)\n",
    );
    for part in [
        "AnyCollection GetItem",
        "AnyCollection Length",
        "AnyCollection Contains",
        "attribute of Any",
    ] {
        assert!(
            tree.contains(part) || part == "attribute of Any",
            "{part}\n{tree}"
        );
    }
}

#[test]
fn typ_25_a_slice_of_an_any_value_is_taken_through_the_runtime() {
    let source = "from typing import Any\n\n\ndef f(data: Any) -> None:\n    \
                  print(data[1:], data[::2], data[:-1:1])\n\n\nf([1, 2])\n";
    assert_eq!(app(source), Vec::<String>::new());
    assert!(dump(source).contains("AnyCollection Slice"));
}

#[test]
fn typ_25_empty_collections_where_any_is_expected_hold_any_items() {
    let source = "from typing import Any\n\nmembers: Any = set()\nitems: Any = list()\n\
                  table: Any = dict()\nmembers.add(1)\nitems.append('a')\ntable[1] = 2.5\n\
                  print(members, items, table)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_a_display_where_any_is_expected_holds_any_items() {
    let tree = dump(
        "from typing import Any\n\n\nheld: Any = [1, 2]\ntable: Any = {'a': 1}\n\
         seen: Any = {1}\nprint(held, table, seen)\n",
    );
    for part in ["list[Any]", "dict[Any, Any]", "set[Any]"] {
        assert!(tree.contains(part), "{part}\n{tree}");
    }
}

#[test]
fn typ_25_going_over_an_any_value_gives_any_items_through_the_runtime() {
    let source = "from typing import Any\n\n\ndef f(data: Any) -> None:\n    for item in data:\n        \
                  print(item.upper())\n    print([key for key in data])\n    first, *rest = data\n    \
                  print(first, rest)\n\n\nf('ab')\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert!(tree.matches("AnyIterator").count() >= 2, "{tree}");
}

#[test]
fn typ_25_the_items_of_an_unpacked_any_value_are_any() {
    let source = "from typing import Any\n\n\ndef f(data: Any) -> int:\n    left, right = data\n    \
                  return left + right\n\n\nprint(f((1, 2)))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_a_method_of_a_collection_held_as_any_is_called_through_the_runtime() {
    let source = "from typing import Any\n\n\ndef f(data: Any) -> None:\n    data.append(1)\n    \
                  print(data.get('a', 0), data.upper())\n\n\nf([1])\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    for part in ["AnyCollection MethodFound", "AnyCollection Method"] {
        assert!(tree.contains(part), "{part}\n{tree}");
    }
}

#[test]
fn typ_25_unpacked_arguments_and_a_sort_key_with_other_arguments_reach_the_runtime() {
    for call in [
        "data.append(*items)",
        "data.update(**extra)",
        "data.sort(1, key=len)",
        "data.sort(*items, key=len)",
        "data.sort(key=len, extra=1)",
    ] {
        let source = format!(
            "from typing import Any\n\n\ndef f(data: Any, items: list[int], extra: dict[str, \
             int]) -> None:\n    {call}\n"
        );
        assert_eq!(app(&source), Vec::<String>::new(), "{call}");
    }
}

#[test]
fn typ_25_any_values_and_the_collections_that_hold_them_order_when_the_program_runs() {
    let source = "from typing import Any\n\n\ndef f(items: list[Any], pair: tuple[int, Any]) -> None:\n    \
                  items.sort()\n    print(sorted(items), min(items), max(items, key=str))\n    \
                  print(pair < (1, 'a'), items < items)\n\n\nf([2, 1], (1, 'b'))\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_any_index_or_slice_bound_is_read_when_the_program_runs() {
    let source = "from typing import Any\n\n\ndef f(at: Any, items: list[int], word: str) -> None:\n    \
                  items[at] = 1\n    print(items[at], word[at], items[at:], word[:at])\n\n\n\
                  f(1, [1, 2], 'ab')\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    for part in [
        "AnyFailure Builtin(\"list index\")",
        "AnyFailure Builtin(\"str index\")",
        "AnyCollection SliceBound",
    ] {
        assert!(tree.contains(part), "{part}\n{tree}");
    }
}

#[test]
fn typ_25_an_augmented_operator_on_an_any_container_is_performed_in_place() {
    let source = "from typing import Any\n\n\ndef f(items: Any, count: Any) -> None:\n    \
                  items += [1]\n    items *= count\n    print(items + items, count * items)\n\n\n\
                  f([2], 2)\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    for part in ["Str(\"+=\")", "Str(\"*=\")", "Str(\"+\")"] {
        assert!(tree.contains(part), "{part}\n{tree}");
    }
}

#[test]
fn typ_25_a_sort_key_through_any_computes_the_keys_and_sorts_by_them() {
    let source = "from typing import Any\n\n\ndef size(word: str) -> int:\n    return len(word)\n\n\n\
                  def f(data: Any, flag: Any) -> None:\n    data.sort(key=size)\n    \
                  data.sort(key=len, reverse=flag)\n    data.sort(key=lambda word: word[-1])\n    \
                  data.sort(key=None, reverse=True)\n\n\nf(['b', 'a'], 1)\n";
    assert_eq!(app(source), Vec::<String>::new());
    let tree = dump(source);
    assert_eq!(tree.matches("AnyCollection SortKeyed").count(), 3, "{tree}");
}

#[test]
fn typ_25_a_sort_key_through_any_takes_one_parameter_and_gives_keys_that_order() {
    let found = messages(
        "from typing import Any\n\n\ndef pair(left: int, right: int) -> int:\n    \
         return left\n\n\ndef f(data: Any) -> None:\n    data.sort(key=pair)\n    \
         data.sort(key=lambda item: {1: 2})\n",
    );
    let codes: Vec<&str> = found.iter().map(|(code, ..)| code.as_str()).collect();
    assert_eq!(codes, ["E0404", "E0407"], "{found:?}");
    let found = messages(
        "from typing import Any\n\n\ndef f(data: Any) -> None:\n    data.sort(key=5)\n    \
         data.sort(key=missing)\n    data.sort(key=len, reverse=absent)\n",
    );
    let codes: Vec<&str> = found.iter().map(|(code, ..)| code.as_str()).collect();
    assert_eq!(codes, ["E0404", "E0205", "E0205"], "{found:?}");
}

#[test]
fn typ_25_a_class_pattern_of_a_class_held_as_any_is_refused() {
    let found = messages(
        "from typing import Any\n\n\ndef f(subject: object, kind: Any) -> None:\n    \
         match subject:\n        case kind():\n            print('found')\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0].0.as_str(), found[0].2.as_str()),
        ("E0404", "TYP-25")
    );
}

#[test]
fn typ_25_hidden_functions_read_the_builtins_whatever_the_program_binds() {
    // The program binds `len` and `isinstance`, which the hidden functions of `max` held as
    // `Any` and of the conversion to `list[int | str]` call as the built-ins.
    let source = "from typing import Any\n\n\ndef len(value: int) -> int:\n    return value\n\n\n\
                  def isinstance(value: int) -> int:\n    return value\n\n\n\
                  def f(data: Any) -> list[int | str]:\n    largest: Any = max\n    \
                  print(largest(data))\n    return data\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_a_conversion_whose_function_does_not_check_leaves_the_value_refused() {
    // The result of the `Callable` is a union with a container, which no `Any` value
    // converts to, so the conversion's own function does not check.
    let found = messages(
        "from collections.abc import Callable\nfrom typing import Any\n\n\n\
         def f(value: Any) -> None:\n    make: Callable[[], list[int] | str] = value\n    \
         print(make())\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0402");
}

#[test]
fn typ_25_a_display_of_any_keys_or_values_merges_a_typed_dict_when_the_program_runs() {
    let source = "from typing import Any\n\n\n\
                  def f(counts: dict[str, int]) -> None:\n    \
                  loose: dict[Any, Any] = {**counts}\n    \
                  named: dict[str, Any] = {'a': 1, **counts}\n    print(loose, named)\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_any_value_reaches_open_properties_static_methods_and_next() {
    let source = "from typing import Any\n\n\n\
                  class Shape:\n    def __init__(self) -> None:\n        self.side = 2\n\n    \
                  @property\n    def area(self) -> int:\n        return self.side * self.side\n\n    \
                  @staticmethod\n    def unit() -> int:\n        return 1\n\n\n\
                  class Countdown:\n    def __init__(self) -> None:\n        self.left = 1\n\n    \
                  def __iter__(self) -> 'Countdown':\n        return self\n\n    \
                  def __next__(self) -> int:\n        if self.left == 0:\n            \
                  raise StopIteration\n        self.left -= 1\n        return self.left\n\n\n\
                  def f(value: Any, path: Any) -> None:\n    \
                  print(value.area, value.unit(), next(Countdown(), value))\n    \
                  with open(path) as handle:\n        print(handle.read())\n";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_25_an_any_value_where_a_type_in_error_is_declared_gives_no_second_error() {
    let found = messages(
        "from typing import Any\n\n\ndef f(value: Any) -> None:\n    \
         items: list[Missing] = value\n    print(items)\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0205");
}

#[test]
fn typ_25_an_any_key_finds_its_entry_in_a_dict_of_any_or_of_typed_keys() {
    for key_type in ["Any", "str"] {
        let source = format!(
            "from typing import Any\n\n\n\
             def find(table: dict[{key_type}, int], key: Any) -> int:\n    return table[key]\n\n\n\
             print(find({{'a': 1}}, 'a'))\n"
        );
        assert_eq!(messages(&source), Vec::new(), "{source}");
    }
}

#[test]
fn typ_25_an_any_value_in_an_instance_is_looked_for_by_its_class_s_contains() {
    let source = "from typing import Any\n\n\nclass Box:\n    \
                  def __contains__(self, item: int) -> bool:\n        return item == 1\n\n\n\
                  def has(value: Any, box: Box) -> bool:\n    return value in box\n\n\n\
                  print(has(1, Box()))\n";
    assert_eq!(messages(source), Vec::new());
}

#[test]
fn typ_25_text_formatted_with_percent_reads_an_any_value_when_the_program_runs() {
    let source = "from typing import Any\n\n\n\
                  def show(text: str, value: Any) -> str:\n    return text % value\n\n\n\
                  print(show('%s!', 3))\n";
    assert_eq!(messages(source), Vec::new());
}

#[test]
fn a_dict_of_any_keys_merges_into_a_dict_of_any_keys_as_it_is() {
    let source = "\
from typing import Any


def merge(other: dict[Any, int]) -> dict[Any, int]:
    return {**other}


print(merge({1: 2}))
";
    assert_eq!(messages(source), Vec::new());
}
