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
    let source = "from collections.abc import Callable\nfrom typing import Any\n\
                  def apply(step: Callable[[int], int], value: int) -> int:\n    return step(value)\n\
                  def twice(value: int) -> int:\n    return value * 2\n\
                  call: Any = apply\n\
                  try:\n    print(call(twice, 3))\nexcept TypeError as error:\n    print(error)\n";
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
