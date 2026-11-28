# typy-test: LIB-32
# typy-expect: rejected E0425 at 7:7
# `heapq.heapify_max` is Python 3.14's, so CPython 3.12 raises `AttributeError`.
import heapq

heap = [3, 1, 4]
heapq.heapify_max(heap)
