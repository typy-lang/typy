# typy-test: DAT-08, DAT-14, DAT-11, DAT-12
# typy-expect: accepted
# A tuple of fixed items and a `tuple[T, ...]` give CPython's results for indexing, slicing,
# comparison, hashing, unpacking, `count` and `index`, and the messages of their errors.


def check_fixed_items() -> None:
    pair = (1, "a")
    triple = (1.5, None, True)
    print(pair[0], pair[1], pair[-1], triple, len(triple), triple[1] is None)


def check_variadic_index_slice() -> None:
    values: tuple[int, ...] = (5, 3, 8, 1, 9, 2)
    print(values[0], values[-1], values[1:4], values[::-2], values[100:], values[-100:2])
    try:
        print(values[10])
    except IndexError as error:
        print("IndexError", error)


def check_count_index() -> None:
    values: tuple[int, ...] = (5, 3, 8, 3, 9, 3)
    print(values.count(3), values.count(7), values.index(8), values.index(3))
    try:
        values.index(7)
    except ValueError as error:
        print("ValueError", error)


def check_compare_order() -> None:
    print((1, 2) < (1, 3), (2, 1) > (1, 9), (1, 2) == (1, 2))
    print((1, "b") < (1, "c"), (1, 2) != (2, 1), max((1, 2), (1, 3)), sorted([(2, "b"), (1, "z"), (2, "a")]))


def check_hash_and_keys() -> None:
    table = {(1, 2): "a", (2, 1): "b"}
    print(table[(1, 2)], (2, 1) in table, hash((1, 2)) == hash((1, 2)), len({(1, 2), (1, 2), (2, 1)}))


def check_concat_repeat() -> None:
    values: tuple[int, ...] = (1, 2)
    print(values + (3,), values * 2, values * 0)


def check_unpacking() -> None:
    first, second, third = (1, "x", 2.5)
    head, *rest = (1, 2, 3, 4)
    *init, last = (1, 2, 3)
    print(first, second, third, head, rest, init, last)
    a, (b, c) = (1, (2, 3))
    print(a, b, c)


def check_membership_iteration() -> None:
    values: tuple[int, ...] = (1, 2, 3)
    print(2 in values, 7 not in values, [v * 2 for v in values], sum(values), min(values), list(reversed(values)))


def check_repr() -> None:
    print(repr((1,)), repr(()), repr(("a", 'b"')), str((1.0, None)), ((1, 2), (3,)))


def check_tuple_of_list() -> None:
    print(tuple([1, 2, 3]), tuple("ab"), tuple(range(3)), tuple(x for x in [4, 5]))


check_fixed_items()
check_variadic_index_slice()
check_count_index()
check_compare_order()
check_hash_and_keys()
check_concat_repeat()
check_unpacking()
check_membership_iteration()
check_repr()
check_tuple_of_list()
