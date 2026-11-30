# typy-test: DAT-10, DAT-15
# typy-expect: accepted
# Each method and operator of `set` gives CPython's result, the order of `int` and `str`
# items included, and the messages of the errors it raises.


def check_add_discard_remove() -> None:
    items = {3, 1, 2}
    items.add(2)
    items.add(10)
    items.discard(99)
    items.discard(1)
    items.remove(3)
    print(sorted(items), len(items))
    try:
        items.remove(42)
    except KeyError as error:
        print("KeyError", error)


def check_pop_empty() -> None:
    items = {5}
    print(items.pop(), items)
    try:
        items.pop()
    except KeyError as error:
        print("KeyError", error)


def check_operators() -> None:
    a = {1, 2, 3, 4}
    b = {3, 4, 5}
    print(a | b, a & b, a - b, b - a, a ^ b)
    print(a <= a, {1} < a, a >= {1, 2}, a > a, a == {4, 3, 2, 1}, a != b, a.isdisjoint({9}))


def check_methods_take_iterables() -> None:
    a = {1, 2, 3}
    print(a.union([4], (5,), range(6, 8)), a.intersection([2, 3, 9]), a.difference(range(2)))
    print(a.symmetric_difference([3, 4]), a.issubset(range(10)), a.issuperset([1, 2]))


def check_update_methods() -> None:
    a = {1, 2, 3}
    a.update([4, 5])
    a.intersection_update(range(2, 6))
    a.difference_update([5])
    a.symmetric_difference_update([4, 9])
    print(sorted(a))


def check_int_order() -> None:
    print({10, 3, 7, 1, 100, 33}, {-1, -2, 5}, set(range(20, 0, -3)))


def check_str_items() -> None:
    words = {"pear", "fig"}
    print(sorted(words), "fig" in words, len(words | {"kiwi"}))


def check_comprehension_and_constructor() -> None:
    none: set[int] = set()
    print({n % 3 for n in range(10)}, set([1, 1, 2]), set("abca") == {"a", "b", "c"}, none)


def check_change_while_iterating() -> None:
    items = {1, 2, 3}
    try:
        for item in items:
            items.add(item * 10)
    except RuntimeError as error:
        print("RuntimeError", error)


def check_copy_clear() -> None:
    items = {1, 2}
    other = items.copy()
    other.add(3)
    items.clear()
    print(items, other, bool(items), len(other))


def check_min_max_sum_sorted() -> None:
    items = {4, 1, 9}
    print(min(items), max(items), sum(items), sorted(items, reverse=True))


check_add_discard_remove()
check_pop_empty()
check_operators()
check_methods_take_iterables()
check_update_methods()
check_int_order()
check_str_items()
check_comprehension_and_constructor()
check_change_while_iterating()
check_copy_clear()
check_min_max_sum_sorted()
