# typy-test: CLS-57
# typy-expect: rejected E0201 at 6:21
from collections import deque

items = deque([1, 2])
print(list(reversed(items)))
