//! Tests of `typing.Self` read as a derived class when the program runs (TYP-36, ADR-0158):
//! a value of the base class where the derived class's `Self` is read raises `TypeError`,
//! where CPython goes on with it, so the conformance suite cannot compare it.

use typy_build::BuildRequest;
use typy_driver::Outcome;

use crate::pipeline::{pipeline, program};

/// Returns what the program `source` writes to standard output when it runs.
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
fn typ_36_a_base_instance_in_a_derived_instance_s_self_attribute_raises_type_error() {
    let source = "from typing import Self\n\n\nclass Node:\n    def __init__(self) -> None:\n        \
                  self.next: Self | None = None\n\n\nclass Named(Node):\n    pass\n\n\n\
                  item = Named()\nview: Node = item\nview.next = Node()\n\
                  try:\n    print(item.next)\nexcept TypeError as error:\n    print(error)\n\
                  view.next = Named()\nprint(type(item.next).__name__)\n";
    assert_eq!(
        output_of(source),
        "cast to Named | None found Node\nNamed\n"
    );
}

#[test]
fn typ_36_a_protocol_value_of_another_class_where_self_is_taken_raises_type_error() {
    let source = "from typing import Protocol, Self\n\n\nclass Ordered(Protocol):\n    \
                  def before(self, other: Self) -> bool: ...\n\n\nclass Score:\n    \
                  def __init__(self, points: int) -> None:\n        self.points = points\n\n    \
                  def before(self, other: Self) -> bool:\n        \
                  return self.points < other.points\n\n\nclass Name:\n    \
                  def __init__(self, text: str) -> None:\n        self.text = text\n\n    \
                  def before(self, other: Self) -> bool:\n        return self.text < other.text\n\n\n\
                  held: list[Ordered] = [Score(3), Name('a'), Score(5)]\n\
                  print(held[0].before(held[2]))\n\
                  try:\n    print(held[0].before(held[1]))\nexcept TypeError:\n    print('refused')\n";
    assert_eq!(output_of(source), "True\nrefused\n");
}
