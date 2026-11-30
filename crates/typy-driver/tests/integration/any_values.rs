//! Tests of an `Any` value converted to a declared type, checked when the program runs
//! (TYP-25, ADR-0125): a value of another type raises `TypeError`, which CPython, holding the
//! value as it is, does not, so the conformance suite cannot compare it.

use typy_build::BuildRequest;
use typy_driver::Outcome;

use crate::pipeline::{pipeline, program};

#[test]
fn typ_25_an_any_value_of_another_type_raises_type_error_where_it_is_converted() {
    let source = "from typing import Any\n\
                  def as_int(value: Any) -> int:\n    return value\n\
                  def as_text(value: Any) -> str | None:\n    return value\n\
                  values: list[Any] = ['ada', True, 2.5]\n\
                  for value in values:\n    try:\n        as_int(value)\n    \
                  except TypeError as error:\n        print(error)\n\
                  try:\n    as_text(3)\nexcept TypeError as error:\n    print(error)\n\
                  print(as_int(4) + 1, as_text(None), as_text('x'))\n";
    let (_guard, main) = program(source);
    let request = BuildRequest::new(&main).unwrap();
    let Ok(Outcome::Executable(artifact)) = pipeline().run(&request).map(|success| success.outcome)
    else {
        panic!("no executable; run `make runtime`");
    };
    let output = std::process::Command::new(&artifact.path).output().unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Any holds str, not int\nAny holds bool, not int\nAny holds float, not int\n\
         Any holds int, not str | None\n5 None x\n"
    );
}

#[test]
fn typ_25_an_argument_the_type_of_the_any_value_does_not_take_raises_type_error() {
    let source = "from typing import Any\n\
                  class Text:\n    def put(self, item: str) -> str:\n        return item\n\
                  class Number:\n    def put(self, item: int) -> int:\n        return item\n\
                  def f(value: Any) -> None:\n    try:\n        print(value.put(1))\n    \
                  except TypeError as error:\n        print(error)\n\
                  f(Number())\nf(Text())\n";
    let (_guard, main) = program(source);
    let request = BuildRequest::new(&main).unwrap();
    let Ok(Outcome::Executable(artifact)) = pipeline().run(&request).map(|success| success.outcome)
    else {
        panic!("no executable; run `make runtime`");
    };
    let output = std::process::Command::new(&artifact.path).output().unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "1\nargument `item` must be a str, and this is an int\n"
    );
}

#[test]
fn typ_25_an_attribute_of_an_any_value_its_type_does_not_take_raises() {
    let source = "from typing import Any\n\
                  class Box:\n    def __init__(self) -> None:\n        self.count = 0\n\
                  def f(box: Any, value: Any) -> None:\n    try:\n        box.count = value\n    \
                  except (TypeError, AttributeError) as error:\n        print(error)\n\
                  f(Box(), 'many')\nf(7, 1)\n";
    let (_guard, main) = program(source);
    let request = BuildRequest::new(&main).unwrap();
    let Ok(Outcome::Executable(artifact)) = pipeline().run(&request).map(|success| success.outcome)
    else {
        panic!("no executable; run `make runtime`");
    };
    let output = std::process::Command::new(&artifact.path).output().unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Any holds str, not int\n\
         'int' object has no attribute 'count' and no __dict__ for setting new attributes\n"
    );
}

#[test]
fn typ_25_a_write_through_any_takes_a_value_the_collection_holds() {
    let source = "from typing import Any\n\
                  def put(data: Any, key: Any, value: Any) -> None:\n    try:\n        \
                  data[key] = value\n        print(data)\n    except TypeError as error:\n        \
                  print(error)\n\
                  numbers = [1, 2]\nnames = ['a']\nflexible: Any = [1, 2]\n\
                  put(numbers, 0, 5)\nput(numbers, 0, 'x')\nput(names, 0, 'b')\n\
                  put(flexible, 0, 'x')\n";
    let (_guard, main) = program(source);
    let request = BuildRequest::new(&main).unwrap();
    let Ok(Outcome::Executable(artifact)) = pipeline().run(&request).map(|success| success.outcome)
    else {
        panic!("no executable; run `make runtime`");
    };
    let output = std::process::Command::new(&artifact.path).output().unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "[5, 2]\n\
         this list holds items of one declared type, which takes no str through Any\n\
         this list holds items of one declared type, which takes no str through Any\n\
         ['x', 2]\n"
    );
}

#[test]
fn typ_25_an_any_container_is_the_same_object_when_typed_and_a_copy_otherwise() {
    let source = "from typing import Any\n\
                  typed: list[int] = [3, 4]\nheld: Any = typed\nsame: list[int] = held\n\
                  loose: Any = [1, 2]\ncopy: list[int] = loose\n\
                  typed.append(5)\nloose.append(6)\nprint(same, copy)\n\
                  wrongs: list[Any] = [[1, 'a'], (1, 2), [True], {'a': 1}]\n\
                  for wrong in wrongs:\n    try:\n        bad: list[int] = wrong\n        \
                  print(bad)\n    except TypeError as error:\n        print(error)\n\
                  table: Any = {'a': [1, 'x']}\n\
                  try:\n    nested: dict[str, list[int]] = table\n    print(nested)\n\
                  except TypeError as error:\n    print(error)\n";
    let (_guard, main) = program(source);
    let request = BuildRequest::new(&main).unwrap();
    let Ok(Outcome::Executable(artifact)) = pipeline().run(&request).map(|success| success.outcome)
    else {
        panic!("no executable; run `make runtime`");
    };
    let output = std::process::Command::new(&artifact.path).output().unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "[3, 4, 5] [1, 2]\nAny holds str, not int\nAny holds tuple, not list[int]\n\
         Any holds bool, not int\nAny holds dict, not list[int]\nAny holds str, not int\n"
    );
}

#[test]
fn typ_25_an_argument_of_a_call_through_any_converts_to_its_parameter_type() {
    let source = "from typing import Any\n\
                  def twice(value: int) -> int:\n    return value * 2\n\
                  call: Any = twice\nprint(call(4))\n\
                  wrongs: list[Any] = ['a', 2.5]\n\
                  for wrong in wrongs:\n    try:\n        print(call(wrong))\n    \
                  except TypeError as error:\n        print(error)\n";
    let (_guard, main) = program(source);
    let request = BuildRequest::new(&main).unwrap();
    let Ok(Outcome::Executable(artifact)) = pipeline().run(&request).map(|success| success.outcome)
    else {
        panic!("no executable; run `make runtime`");
    };
    let output = std::process::Command::new(&artifact.path).output().unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "8\nAny holds str, not int\nAny holds float, not int\n"
    );
}

#[test]
fn typ_25_a_call_through_any_of_a_function_whose_parameter_any_does_not_reach_raises() {
    let source = "from typing import Any\n\
                  def apply(steps: list[int] | str, value: int) -> int:\n    return value * 2\n\
                  call: Any = apply\n\
                  try:\n    print(call([1], 3))\nexcept TypeError as error:\n    print(error)\n";
    let (_guard, main) = program(source);
    let request = BuildRequest::new(&main).unwrap();
    let Ok(Outcome::Executable(artifact)) = pipeline().run(&request).map(|success| success.outcome)
    else {
        panic!("no executable; run `make runtime`");
    };
    let output = std::process::Command::new(&artifact.path).output().unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "apply() has a parameter of a type an Any argument does not convert to in TyPy\n"
    );
}

/// Returns what the program `source` writes to standard output.
fn output_of(source: &str) -> String {
    let (_guard, main) = program(source);
    let request = BuildRequest::new(&main).unwrap();
    let Ok(Outcome::Executable(artifact)) = pipeline().run(&request).map(|success| success.outcome)
    else {
        panic!("no executable; run `make runtime`");
    };
    let output = std::process::Command::new(&artifact.path).output().unwrap();
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn typ_25_an_any_value_of_another_shape_raises_where_a_container_or_tuple_is_declared() {
    let source = "from typing import Any\n\
                  def items(value: Any) -> list[int | str]:\n    return value\n\
                  def pair(value: Any) -> tuple[int, str]:\n    return value\n\
                  shapes: list[Any] = ['ab', [1.5]]\n\
                  for shape in shapes:\n    try:\n        print(items(shape))\n    \
                  except TypeError as error:\n        print(error)\n\
                  tuples: list[Any] = [(1,), (1, 2)]\n\
                  for each in tuples:\n    try:\n        print(pair(each))\n    \
                  except TypeError as error:\n        print(error)\n";
    assert_eq!(
        output_of(source),
        "Any holds str, not list[int | str]\nAny holds float, not int | str\n\
         Any holds tuple, not tuple[int, str]\nAny holds int, not str\n"
    );
}

#[test]
fn typ_25_a_builtin_held_as_any_counts_its_arguments_and_keywords() {
    let source = "from typing import Any\n\
                  size: Any = len\nshow: Any = print\norder: Any = sorted\n\
                  for call in [lambda: size(), lambda: size([1], [2]), lambda: size(obj=[1]), \
                  lambda: order([1], cmp=None), lambda: show(1, file=None)]:\n    try:\n        \
                  call()\n    except TypeError as error:\n        print(error)\n";
    assert_eq!(
        output_of(source),
        "len() takes exactly one argument (0 given)\n\
         len() takes exactly one argument (2 given)\nlen() takes no keyword arguments\n\
         sorted() got an unexpected keyword argument 'cmp'\n\
         print() got an unexpected keyword argument 'file'\n"
    );
}

#[test]
fn typ_25_a_generic_class_or_a_protocol_held_as_any_raises_when_called() {
    let source = "from typing import Any, Protocol\n\
                  class Box[T]:\n    def __init__(self, item: T) -> None:\n        self.item = item\n\
                  class Sized(Protocol):\n    def size(self) -> int: ...\n\
                  print(Box(1).item)\n\
                  for held in [Box, Sized]:\n    value: Any = held\n    try:\n        value(1)\n    \
                  except TypeError as error:\n        print(error)\n";
    assert_eq!(
        output_of(source),
        "1\nBox() cannot be called through Any in TyPy, which makes a copy of a generic class \
         for each set of types\nProtocols cannot be instantiated\n"
    );
}

#[test]
fn typ_25_a_value_held_as_any_converted_to_a_callable_is_called_when_the_callable_is() {
    let source = "from collections.abc import Callable\nfrom typing import Any\n\
                  number: Any = 3\nstep: Callable[[int], int] = number\nprint('converted')\n\
                  try:\n    step(1)\nexcept TypeError as error:\n    print(error)\n";
    assert_eq!(
        output_of(source),
        "converted\n'int' object is not callable\n"
    );
}
