# typy-test: LIB-35
# typy-expect: accepted
# A deque is iterated front first by every means CPython offers.
from collections import deque

items = deque([3, 1, 2])
items.appendleft(4)
for item in items:
    print(item)
print(list(items), sorted(items), sum(items), 2 in items, 9 in items)
print([x * 2 for x in items], {x % 2 for x in items}, max(items), min(items))
print(any(x > 3 for x in items), all(x > 0 for x in items), tuple(items))
