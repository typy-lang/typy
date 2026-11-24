//! Attribute paths a test or an assignment narrows, as mypy narrows them, each read through
//! a check for `None`, and `or` of an optional (TYP-38, ADR-0124).

use crate::common::{app, dump};

const NODE: &str = "class Node:\n    def __init__(self, value: int) -> None:\n        \
                    self.value = value\n        self.next: Node | None = None\n        \
                    self.items: list[int] | None = None\n\n    def clear(self) -> None:\n        \
                    self.next = None\n\n\nclass Walker:\n    def __init__(self) -> None:\n        \
                    self.head: Node | None = None\n\n\n";

/// Returns the codes of the diagnostics of the classes of `NODE` followed by `function`.
fn codes(function: &str) -> Vec<String> {
    app(&format!("{NODE}{function}"))
}

#[test]
fn typ_38_a_test_narrows_an_attribute_path() {
    let accepted = [
        "def f(node: Node) -> int:\n    if node.next is not None:\n        \
         return node.next.value\n    return 0\n",
        "def f(node: Node) -> int:\n    if node.next:\n        return node.next.value\n    \
         return 0\n",
        "def f(node: Node) -> int:\n    if node.next is None:\n        return 0\n    \
         return node.next.value\n",
        "def f(node: Node) -> int:\n    assert node.next is not None\n    \
         return node.next.value\n",
        "def f(node: Node) -> int:\n    \
         return node.next.value if node.next is not None else 0\n",
        "def f(node: Node) -> int:\n    if node.next is None or node.next.value > 3:\n        \
         return 0\n    return node.next.value\n",
        "def f(walker: Walker) -> int:\n    \
         if walker.head is not None and walker.head.next is not None:\n        \
         return walker.head.next.value\n    return 0\n",
        "def f(node: Node) -> int:\n    while node.next is not None:\n        \
         node = node.next\n    return node.value\n",
    ];
    for function in accepted {
        assert_eq!(codes(function), Vec::<String>::new(), "{function}");
    }
}

#[test]
fn typ_38_an_assignment_of_a_value_narrows_the_path() {
    let accepted = [
        "def f(node: Node) -> int:\n    node.next = Node(2)\n    return node.next.value\n",
        "def f(node: Node) -> int:\n    node.next = Node(2)\n    node.next.next = Node(3)\n    \
         return node.next.next.value\n",
        "def f(walker: Walker) -> int:\n    walker.head = Node(1)\n    \
         walker.head.items = [1]\n    return len(walker.head.items)\n",
    ];
    for function in accepted {
        assert_eq!(codes(function), Vec::<String>::new(), "{function}");
    }
}

#[test]
fn typ_38_an_assignment_ends_the_narrowing() {
    let refused = [
        // `None` assigned to the path.
        "def f(node: Node) -> int:\n    node.next = Node(2)\n    node.next = None\n    \
         return node.next.value\n",
        // A value that may be `None`.
        "def f(node: Node, given: Node | None) -> int:\n    node.next = given\n    \
         return node.next.value\n",
        // The variable the path starts from.
        "def f(node: Node) -> int:\n    if node.next is not None:\n        \
         node = Node(0)\n        return node.next.value\n    return 0\n",
        // A path it is read through.
        "def f(walker: Walker) -> int:\n    \
         if walker.head is not None and walker.head.next is not None:\n        \
         walker.head = Node(0)\n        return walker.head.next.value\n    return 0\n",
        // The attribute, through an object that is no path, which may be the same object.
        "def other() -> Node:\n    return Node(0)\n\n\ndef f(node: Node) -> int:\n    \
         if node.next is not None:\n        other().next = None\n        \
         return node.next.value\n    return 0\n",
        // A value that is not `None`, through an object that is no path.
        "def other() -> Node:\n    return Node(0)\n\n\ndef f(node: Node) -> int:\n    \
         if node.next is not None:\n        other().next = Node(1)\n        \
         return node.next.value\n    return 0\n",
    ];
    for function in refused {
        assert_eq!(codes(function), ["E0412"], "{function}");
    }
}

#[test]
fn typ_38_a_loop_that_assigns_the_attribute_ends_the_narrowing_inside() {
    let assigning = "def f(node: Node) -> int:\n    total = 0\n    \
                     if node.next is not None:\n        for _ in range(3):\n            \
                     total += node.next.value\n            node.next = None\n    \
                     return total\n";
    assert_eq!(codes(assigning), ["E0412"]);
    let reading = "def f(node: Node) -> int:\n    total = 0\n    \
                   if node.next is not None:\n        for step in range(3):\n            \
                   total += node.next.value + step\n    return total\n";
    assert_eq!(codes(reading), Vec::<String>::new());
}

#[test]
fn typ_38_a_call_keeps_the_narrowing_and_the_read_is_checked() {
    let tree = dump(&format!(
        "{NODE}def f(node: Node) -> int:\n    if node.next is not None:\n        \
         node.clear()\n        return node.next.value\n    return 0\n\n\nprint(f(Node(1)))\n"
    ));
    assert!(tree.contains("NoneChecked"), "{tree}");
    assert!(tree.contains("has no attribute 'value'"), "{tree}");
}

#[test]
fn typ_38_or_of_an_optional_has_the_type_it_holds() {
    let accepted = [
        "def f(node: Node) -> int:\n    return sum(node.items or [])\n",
        "def f(name: str | None) -> str:\n    return (name or 'none').upper()\n",
        "def f(first: str | None, second: str | None) -> str:\n    \
         return first or second or 'none'\n",
    ];
    for function in accepted {
        assert_eq!(codes(function), Vec::<String>::new(), "{function}");
    }
}

#[test]
fn typ_38_or_and_and_that_may_give_none_stay_optional() {
    let refused = [
        "def f(first: str | None, second: str | None) -> str:\n    \
         return (first or second).upper()\n",
        "def f(name: str | None) -> str:\n    return (name and 'set').upper()\n",
    ];
    for function in refused {
        assert_eq!(codes(function), ["E0412"], "{function}");
    }
    let mixed = "def f(count: int | None) -> int:\n    return count or 'none'\n";
    assert_eq!(codes(mixed), ["E0303"]);
    // A `None` operand before the last keeps the result optional.
    let with_none = "def f(name: str | None) -> str:\n    return name or None or 'none'\n";
    assert_eq!(codes(with_none), ["E0405"]);
}
