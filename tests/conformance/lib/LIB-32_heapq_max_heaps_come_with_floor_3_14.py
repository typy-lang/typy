# typy-test: LIB-32
# typy-expect: accepted
# typy-python: 3.14
# The max-heap functions of `heapq` are Python 3.14's: the largest item is first, and an
# empty heap raises `IndexError`.
import heapq

heap = [3, 1, 4, 1, 5, 9, 2, 6]
empty: list[int] = []
heapq.heapify_max(heap)
print(heap)
heapq.heappush_max(heap, 7)
print(heap)
print(heapq.heappushpop_max(heap, 10), heapq.heappushpop_max(heap, 0), heap)
print(heapq.heapreplace_max(heap, 3), heapq.heappop_max(heap), heap)
print(heapq.heappushpop_max(empty, 4))
try:
    heapq.heappop_max(empty)
except IndexError as error:
    print("IndexError", error)
try:
    heapq.heapreplace_max(empty, 1)
except IndexError as error:
    print("IndexError", error)
