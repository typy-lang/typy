# typy-test: LIB-35
# typy-expect: accepted
# `deque`, `defaultdict`, `Counter` and `OrderedDict` of `collections` give CPython's results
# for their methods, their limits and the messages of their errors.
from collections import Counter, OrderedDict, defaultdict, deque


def check_deque_ends() -> None:
    queue: deque[int] = deque([1, 2, 3])
    queue.append(4)
    queue.appendleft(0)
    queue.extend([5, 6])
    queue.extendleft([-1, -2])
    print(queue, queue.pop(), queue.popleft(), queue, len(queue), queue[0], queue[-1])


def check_deque_maxlen() -> None:
    window: deque[int] = deque(maxlen=3)
    for n in range(6):
        window.append(n)
    print(window, window.maxlen, list(window))
    window.appendleft(99)
    print(window)


def check_deque_rotate_and_search() -> None:
    queue: deque[int] = deque([1, 2, 3, 4, 5])
    queue.rotate(2)
    print(queue)
    queue.rotate(-3)
    print(queue, queue.count(3), queue.index(4), 5 in queue)
    queue.remove(3)
    queue.insert(1, 9)
    queue.reverse()
    print(queue)


def check_deque_iteration() -> None:
    queue: deque[int] = deque([3, 1, 2])
    print([n * 2 for n in queue], sum(queue), sorted(queue), list(queue), queue == deque([3, 1, 2]))


def check_defaultdict_factories() -> None:
    groups: defaultdict[str, list[int]] = defaultdict(list)
    for word, n in [("a", 1), ("b", 2), ("a", 3)]:
        groups[word].append(n)
    counts: defaultdict[str, int] = defaultdict(int)
    for letter in "banana":
        counts[letter] += 1
    print(groups, dict(counts), groups["missing"], "missing" in groups, len(groups))


def check_defaultdict_get_does_not_add() -> None:
    counts: defaultdict[str, int] = defaultdict(int)
    print(counts.get("x"), "x" in counts, counts["x"], "x" in counts)


def check_counter_basics() -> None:
    tally = Counter("abracadabra")
    print(tally.most_common(2), tally["a"], tally["z"], sorted(tally.elements())[:4], tally.total())


def check_counter_arithmetic() -> None:
    first = Counter(a=3, b=1)
    second = Counter(a=1, b=2, c=1)
    print(first + second, first - second, first & second, first | second)
    first.update("aab")
    first.subtract(["a"])
    print(first, +Counter(a=-1, b=2), -Counter(a=-1))


def check_ordereddict_moves() -> None:
    ordered: OrderedDict[str, int] = OrderedDict()
    ordered["a"] = 1
    ordered["b"] = 2
    ordered["c"] = 3
    ordered.move_to_end("a")
    ordered.move_to_end("c", last=False)
    print(ordered, list(ordered), ordered.popitem(), ordered.popitem(last=False), ordered)


def check_ordereddict_equality() -> None:
    first: OrderedDict[str, int] = OrderedDict([("a", 1), ("b", 2)])
    second: OrderedDict[str, int] = OrderedDict([("b", 2), ("a", 1)])
    print(first == second, dict(first) == dict(second), first == {"b": 2, "a": 1})


check_deque_ends()
check_deque_maxlen()
check_deque_rotate_and_search()
check_deque_iteration()
check_defaultdict_factories()
check_defaultdict_get_does_not_add()
check_counter_basics()
check_counter_arithmetic()
check_ordereddict_moves()
check_ordereddict_equality()
