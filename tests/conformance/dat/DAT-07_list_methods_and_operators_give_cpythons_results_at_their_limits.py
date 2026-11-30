# typy-test: DAT-07, DAT-11, DAT-12, LIB-03
# typy-expect: accepted
# Each method and operator of `list` gives CPython's result at its limits: indexes past either
# end, negative counts and steps, empty lists, and the messages of the errors it raises.


def check_append_insert() -> None:
    items = [3, 1, 4, 1, 5, 9, 2, 6]
    items.append(5)
    items.insert(0, 7)
    items.insert(-1, 8)
    items.insert(100, 10)
    items.insert(-100, 0)
    print(items, len(items))


def check_pop() -> None:
    items = [0, 7, 3, 1, 4, 1, 5, 9, 2, 6, 8, 5, 10]
    print(items.pop(), items.pop(0), items.pop(-2), items)
    empty: list[int] = []
    try:
        empty.pop()
    except IndexError as error:
        print("IndexError", error)
    try:
        items.pop(100)
    except IndexError as error:
        print("IndexError", error)


def check_index_errors() -> None:
    items = [1, 2, 3]
    try:
        print(items[100])
    except IndexError as error:
        print("IndexError", error)
    try:
        items[-100] = 1
    except IndexError as error:
        print("IndexError", error)
    print(items[-1], items[-3])


def check_extend_list() -> None:
    items = [1]
    items.extend([2, 3])
    items.extend([])
    print(items)


def check_copy_reverse_sort() -> None:
    items = [3, 1, 4, 1, 5, 9, 2, 6]
    copied = items.copy()
    copied.reverse()
    print(copied, items == copied, items[::-1] == copied)
    copied.sort()
    print(copied)
    copied.sort(reverse=True)
    print(copied)


def check_sort_key_stable() -> None:
    words = ["pear", "Fig", "apple", "fig", "Apple"]
    words.sort(key=str.lower)
    print(words)
    words.sort(key=len, reverse=True)
    print(words)


def check_repeat_concat() -> None:
    print([1, 2] * 3, [1, 2] * 0, [1, 2] * -1, 2 * [0], [1] + [2, 3])
    grid = [[0] * 2] * 2
    grid[0][0] = 5
    print(grid)


def check_augmented_shares() -> None:
    growing = [1]
    alias = growing
    growing += [2, 3]
    growing *= 2
    print(growing, alias)


def check_compare() -> None:
    print([1, 2, 3] < [1, 2, 4], [1, 2] < [1, 2, 0], [] < [0], [3] > [2, 9], [1, 2] == [1, 2])
    print([1, 2] <= [1, 2], [2] >= [1, 5])


def check_membership_len_truth() -> None:
    items = [1, 2, 3]
    none: list[int] = []
    print(2 in items, 99 not in items, len(none), bool(none), bool([0]))


def check_slices() -> None:
    items = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]
    print(items[2:5], items[-3:], items[:100], items[100:], items[::3], items[5:1:-2])
    print(items[-100:2], items[::-1][:3], items[1:-1:4], items[3:3])


def check_slice_assign_and_delete() -> None:
    items = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]
    items[1:3] = [10, 11, 12]
    print(items)
    items[::2] = [0, 0, 0, 0, 0, 0]
    print(items)
    del items[::3]
    print(items)
    del items[1:2]
    print(items)
    try:
        items[::2] = [1]
    except ValueError as error:
        print("ValueError", error)


def check_clear() -> None:
    items = [1, 2]
    alias = items
    items.clear()
    print(items, alias, len(alias))


def check_min_max_sum_sorted() -> None:
    items = [3, 1, 4, 1, 5]
    print(min(items), max(items), sum(items), sorted(items), sorted(items, reverse=True))
    print(list(reversed(items)), list(enumerate(items))[:2])


def check_nested_and_repr() -> None:
    nested = [[1, 2], [], [3]]
    print(nested, len(nested), [x for row in nested for x in row])
    mixed: list[float | None] = [1.5, None, 2.0]
    print(repr(["a", 'b"', "c'"]), str(mixed))


check_append_insert()
check_pop()
check_index_errors()
check_extend_list()
check_copy_reverse_sort()
check_sort_key_stable()
check_repeat_concat()
check_augmented_shares()
check_compare()
check_membership_len_truth()
check_slices()
check_slice_assign_and_delete()
check_clear()
check_min_max_sum_sorted()
check_nested_and_repr()
