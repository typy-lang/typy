# typy-test: TYP-23
# typy-expect: accepted
# A fixed tuple that holds an `object` compares with a tuple of other types item by item, and
# an `object` is found in a tuple of other types, as CPython compares them.


def compare(value: object) -> None:
    pair = (value, 2)
    print((1, 2) == pair, (1, 2) != pair, value in (1, 2), 1 in pair, (value, 1) == (1, value))


compare(1)
compare("x")
