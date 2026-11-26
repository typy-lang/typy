# typy-test: LIB-27
# typy-expect: accepted
# `bisect` and `heapq` take a key function, which orders items of any type by values of
# another; the items themselves are never compared.
import bisect
import heapq
from dataclasses import dataclass


@dataclass
class Task:
    name: str
    due: int


def due(task: Task) -> int:
    return task.due


tasks = [Task("a", 1), Task("b", 3), Task("c", 3), Task("d", 7)]
print(bisect.bisect_left(tasks, 3, key=due), bisect.bisect_right(tasks, 3, key=due))
print(bisect.bisect(tasks, 5, key=lambda task: task.due))
print(bisect.bisect_left(tasks, 3, 2, key=due), bisect.bisect_right(tasks, 3, 0, 2, key=due))
bisect.insort(tasks, Task("e", 3), key=due)
bisect.insort_left(tasks, Task("f", 3), key=due)
bisect.insort_right(tasks, Task("g", 0), key=lambda task: task.due)
print([task.name for task in tasks])
numbers = [1, 3, 3, 9]
print(bisect.bisect_left(numbers, 3), bisect.bisect_right(numbers, 3, key=None))
bisect.insort_left(numbers, 0, key=None)
print(numbers)
words = ["bb", "a", "dddd", "ccc"]
print(heapq.nsmallest(2, words, key=lambda word: len(word)))
print(heapq.nlargest(2, words, key=lambda word: len(word)), heapq.nsmallest(1, words, key=len))
print([task.name for task in heapq.nsmallest(3, tasks, key=due)])
print([task.name for task in heapq.nlargest(9, tasks, key=due)])
print(heapq.nsmallest(0, tasks, key=due), heapq.nlargest(2, [5, 1, 4], key=None))
early = [Task("x", 1), Task("y", 4)]
print([task.name for task in heapq.merge(early, [Task("z", 2)], key=due)])
late = [Task("x", 4), Task("y", 1)]
print([task.name for task in heapq.merge(late, [Task("z", 2)], [], key=due, reverse=True)])
print(list(heapq.merge(["a", "ccc"], ["bb"], key=lambda word: len(word))))
try:
    bisect.bisect_left(tasks, 1, -1, key=due)
except ValueError:
    print("ValueError")
