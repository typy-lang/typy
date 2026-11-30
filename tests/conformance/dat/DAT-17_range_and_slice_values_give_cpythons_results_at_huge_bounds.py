# typy-test: DAT-17, DAT-12, CLS-23
# typy-expect: accepted
# `range` and `slice` are values with CPython's length, indexing, slicing, membership,
# equality, text and errors, at huge bounds too.


def check_range_basics() -> None:
    r = range(2, 20, 3)
    print(r, len(r), r[0], r[-1], r[1:3], r[::-1], list(r), 5 in r, 6 in r, r.index(8), r.count(11))


def check_range_huge() -> None:
    big = range(0, 2**70, 3)
    print(big[10**20], big[-1], big[2**65:2**65 + 6:2], 2**69 in big, big.index(3 * 10**15))
    try:
        print(len(big))
    except OverflowError as error:
        print("OverflowError", error)


def check_range_attributes() -> None:
    r = range(1, 10, 2)
    print(r.start, r.stop, r.step, repr(range(3)), hash(range(3)) == hash(range(0, 3)), 4.0 in r, 5.0 in r, True in r)


def check_slice_objects() -> None:
    s = slice(1, None, 2)
    print(s, s.start, s.stop, s.step, s.indices(10), slice(None).indices(3), [0, 1, 2, 3, 4][s], "abcdef"[s])
    print(slice(1, 2) == slice(1, 2, None), hash(slice(1, 2)) == hash(slice(1, 2)))
    try:
        slice(None, None, 0).indices(5)
    except ValueError as error:
        print("ValueError", error)


check_range_basics()
check_range_huge()
check_range_attributes()
check_slice_objects()
