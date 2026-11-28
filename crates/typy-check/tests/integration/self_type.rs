//! `typing.Self`: the class a method is called through, in its parameters and result
//! (TYP-30, ADR-0113), and in a static method, a generic or a protocol class, an attribute's
//! annotation and inside another type (TYP-36, ADR-0158).

use crate::common::{app, messages};

const SHAPE: &str = "from typing import Self\n\n\nclass Shape:\n    \
                     def __init__(self, size: float) -> None:\n        self.size = size\n\n    \
                     def grown(self, factor: float) -> Self:\n        \
                     self.size = self.size * factor\n        return self\n\n    \
                     def same(self, other: Self) -> bool:\n        \
                     return self.size == other.size\n\n    @classmethod\n    \
                     def unit(cls) -> Self:\n        return cls(1.0)\n\n\n\
                     class Circle(Shape):\n    def label(self) -> str:\n        \
                     return 'circle'\n\n\n";

#[test]
fn typ_30_a_call_gives_the_class_it_is_made_through() {
    let accepted = [
        format!("{SHAPE}c: Circle = Circle(1.0).grown(2.0)\nprint(c.label())\n"),
        format!("{SHAPE}u: Circle = Circle.unit()\ns: Shape = Shape.unit()\nprint(u.label(), s)\n"),
        format!("{SHAPE}print(Circle(1.0).same(Circle(2.0)), Shape.same(Shape(1.0), Circle(1.0)))\n"),
        // `Self | None`, `self` through another method, and a conditional of two.
        "from typing import Self\n\n\nclass Node:\n    def first(self, keep: bool) -> Self | None:\n        \
         if keep:\n            return self\n        return None\n\n    \
         def again(self) -> Self:\n        return self.chained()\n\n    \
         def chained(self) -> Self:\n        return self\n\n    \
         def either(self, other: Self, mine: bool) -> Self:\n        \
         return self if mine else other\n\n\nnode = Node()\nprint(node.first(False), node.again(), node.either(node, True))\n"
            .to_owned(),
    ];
    for source in accepted {
        assert_eq!(app(&source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn typ_30_an_instance_of_another_class_is_no_self() {
    let found = messages(
        &format!("{SHAPE}c: Circle = Circle(1.0).grown(2.0)\n")
            .replace("        return self\n", "        return Shape(1.0)\n"),
    );
    assert!(
        found
            .iter()
            .any(|(code, _, rule)| code == "E0433" && rule == "TYP-30"),
        "{found:?}"
    );
    let found = messages(&format!("{SHAPE}print(Circle(1.0).same(Shape(2.0)))\n"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0404", "{found:?}");
    // A call of a method returning `Self` with an argument it refuses gives that error alone.
    let found = messages(&format!("{SHAPE}print(Circle(1.0).grown('2'))\n"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0404", "{found:?}");
    // Either branch of a conditional must be the instance.
    let found = messages(
        &format!("{SHAPE}c: Circle = Circle(1.0).grown(2.0)\n").replace(
            "        return self\n",
            "        return Shape(1.0) if factor else self\n",
        ),
    );
    assert!(
        found.iter().any(|(code, _, _)| code == "E0433"),
        "{found:?}"
    );
}

#[test]
fn typ_36_self_is_accepted_wherever_a_class_gives_it() {
    let accepted = [
        // Inside another type, in a result and a parameter.
        "from typing import Self\n\n\nclass Node:\n    def listed(self) -> list[Self]:\n        \
         return [self]\n\n    def link(self, others: list[Self]) -> None:\n        \
         others.append(self)\n\n\nprint(len(Node().listed()))\n",
        // A static method, a generic class and a protocol.
        "from typing import Self\n\n\nclass Node:\n    @staticmethod\n    \
         def pick(first: Self, second: Self) -> Self:\n        return first\n\n\n\
         print(Node.pick(Node(), Node()))\n",
        "from typing import Self\n\n\nclass Box[T]:\n    def same(self) -> Self:\n        \
         return self\n\n\nprint(Box[int]().same())\n",
        "from typing import Protocol, Self\n\n\nclass Grows(Protocol):\n    \
         def grown(self) -> Self: ...\n",
        // An attribute and a variable of a method's body.
        "from typing import Self\n\n\nclass Node:\n    def __init__(self) -> None:\n        \
         self.next: Self | None = None\n\n    def last(self) -> Self:\n        \
         node: Self = self\n        while node.next is not None:\n            \
         node = node.next\n        return node\n\n\nprint(Node().last())\n",
    ];
    for source in accepted {
        assert_eq!(app(source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn typ_36_self_outside_a_class_is_refused() {
    let cases = [
        "from typing import Self\n\nvalue: Self | None = None\n",
        "from typing import Self\n\n\ndef first(nodes: list[Self]) -> None:\n    pass\n",
        "from typing import ClassVar, Self\n\n\nclass Node:\n    shared: ClassVar[Self]\n",
    ];
    for source in cases {
        let found = messages(source);
        assert!(
            found
                .iter()
                .any(|(code, _, rule)| code == "E0435" && rule == "TYP-36"),
            "{source}\n{found:?}"
        );
    }
}

#[test]
fn typ_36_an_instance_of_the_own_class_where_self_is_declared_is_refused() {
    let cases = [
        "from typing import Self\n\n\nclass Node:\n    @staticmethod\n    def make() -> Self:\n        \
         return Node()\n",
        "from typing import Self\n\n\nclass Node:\n    def __init__(self) -> None:\n        \
         self.next: Self | None = None\n\n    def wrong(self) -> None:\n        \
         self.next = Node()\n",
        "from typing import Self\n\n\nclass Node:\n    def many(self) -> list[Self]:\n        \
         return [self, Node()]\n",
    ];
    for source in cases {
        let found = messages(source);
        assert!(
            found.iter().any(|(code, _, _)| code == "E0433"),
            "{source}\n{found:?}"
        );
    }
}

#[test]
fn typ_36_self_inside_another_type_reads_as_the_class_that_declares_it() {
    let source = "from typing import Self\n\n\nclass Tree:\n    def __init__(self) -> None:\n        \
                  self.kids: list[Self] = []\n\n\nclass Labelled(Tree):\n    \
                  def label(self) -> str:\n        return 'x'\n\n\n\
                  print([kid.label() for kid in Labelled().kids])\n";
    let found = messages(source);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0414", "{found:?}");
}

#[test]
fn typ_30_a_method_naming_self_takes_more_values_by_position_or_from_a_list() {
    let source = "\
from typing import Self


class Node:
    def __init__(self, value: int) -> None:
        self.value = value

    def join(self, other: Self, *extra: int) -> Self:
        self.value += other.value + sum(extra)
        return self


class Leaf(Node):
    pass


more = [4, 5]
print(Leaf(1).join(Leaf(2), 3).value, Leaf(1).join(Leaf(2), *more).value)
";
    assert_eq!(app(source), Vec::<String>::new());
}

#[test]
fn typ_30_an_undefined_name_where_self_is_wanted_reports_only_the_name() {
    let cases = [
        "from typing import Self\n\n\nclass Node:\n    def again(self) -> Self:\n        \
         return missing\n",
        "from typing import Self\n\n\nclass Node:\n    def merge(self, other: Self) -> Self:\n        \
         return self\n\n\nclass Leaf(Node):\n    pass\n\n\nprint(Leaf().merge(missing))\n",
    ];
    for source in cases {
        let found = messages(source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!(
            (found[0].0.as_str(), found[0].1.as_str()),
            ("E0205", "`missing` is not defined"),
            "{source}"
        );
    }
}
