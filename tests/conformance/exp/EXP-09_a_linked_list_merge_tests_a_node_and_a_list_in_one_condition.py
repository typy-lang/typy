# typy-test: EXP-09
# typy-python: 3.14
# typy-expect: accepted
# From Python 3.14 a class body's annotations are read when they are used, so a node may
# name its own class.
class ListNode:
    val: int = 0
    next: ListNode | None = None

    def __init__(self, val: int = 0, next: ListNode | None = None) -> None:
        self.val = val
        self.next = next


def merge(first: ListNode | None, second: ListNode | None) -> ListNode | None:
    if not first or not second:
        return first or second
    head = first
    if first.val > second.val:
        head = second
        second = second.next
    else:
        first = first.next
    current = head
    while first and second:
        if first.val < second.val:
            current.next = first
            first = first.next
        else:
            current.next = second
            second = second.next
        current = current.next
    current.next = second if not first else first
    return head


def matches(received: ListNode | None, expected: list[int]) -> bool:
    if received and expected:
        for each in expected:
            if received and received.val != each:
                return False
            received = received.next if received else None
    return True


merged = merge(ListNode(1, ListNode(2, ListNode(4))), ListNode(1, ListNode(3, ListNode(4))))
print(matches(merged, [1, 1, 2, 3, 4, 4]), matches(merged, [1, 2]))
