# typy-test: LIB-33
# typy-expect: accepted
# The memo of a deep copy holds each copy it made and a list of the originals, so a second
# deep copy through it reuses the first one's copies; a structure nested past the stack's
# limit raises RecursionError.
import copy
from typing import Any

memo: dict[int, Any] = {}
shared = [1]
first = copy.deepcopy(shared, memo)
second = copy.deepcopy([shared, [2]], memo)
second[0].append(2)
print(first, second, len(memo))
memo_list = copy.deepcopy([[1], [2]], {})
print(memo_list)
nested: list[Any] = []
current = nested
for _ in range(200_000):
    inner: list[Any] = []
    current.append(inner)
    current = inner
try:
    copy.deepcopy(nested)
    print("copied")
except RecursionError:
    print("RecursionError")
