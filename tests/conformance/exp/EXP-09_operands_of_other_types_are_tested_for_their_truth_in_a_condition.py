# typy-test: EXP-09
# typy-expect: accepted
# Where only the truth of `and` or `or` is read, in a condition or under `not`, each
# operand is tested in turn, whatever its type, as CPython tests it.
class Node:
    def __init__(self, value: int, next: "Node | None" = None) -> None:
        self.value = value
        self.next = next


def shown(label: str, result: int) -> int:
    print("read", label)
    return result


def count(node: Node | None, limit: list[int]) -> int:
    seen = 0
    while node and limit and seen < limit[0]:
        seen += 1
        node = node.next
    return seen


chain = Node(1, Node(2, Node(3)))
names: list[str] = []
empty: Node | None = None
if chain and names:
    print("both")
elif chain or names:
    print("either", chain.value if chain else -1)
if not (empty and names):
    print("not both")
if shown("a", 0) and shown("b", 1):
    print("never")
if shown("c", 2) or shown("d", 3):
    print("first decides")
print(count(chain, [2]), count(chain, []), count(empty, [5]))
values = [n for n in [chain, empty] if n and n.value > 0]
print(len(values), "yes" if chain and "text" else "no")
assert chain and [1], "kept"
node: Node | None = chain
if node and node.value == 1 and node.next:
    print(node.next.value)
