# typy-test: DAT-07, DAT-08, DAT-01, DAT-02, DAT-17, LIB-35
# typy-expect: accepted
# typy-python: 3.14
# The errors of searches, unpacking, division by zero, `range.index`, `deque.remove` and
# `date` give the messages CPython 3.14 and later give, which name the method and the value.
from collections import deque
from datetime import date, timedelta


def check_list_searches() -> None:
    items = [3, 1, 4, 1, 5]
    print(items.count(1), items.count(42), items.index(4), items.index(1))
    items.remove(1)
    print(items)
    try:
        items.remove(42)
    except ValueError as error:
        print("ValueError", error)
    try:
        items.index(42)
    except ValueError as error:
        print("ValueError", error)


def check_tuple_unpacking() -> None:
    data: tuple[int, ...] = (1, 2, 3)
    try:
        x, y = data
        print(x, y)
    except ValueError as error:
        print("ValueError", error)
    try:
        p, q, r, s = data
        print(p, q, r, s)
    except ValueError as error:
        print("ValueError", error)


def check_int_division() -> None:
    for a, b in [(7, 2), (-7, 2), (7, -2), (-7, -2), (10**20, 3), (-(10**20), 7)]:
        print(a // b, a % b, divmod(a, b), a / b)
    try:
        print(1 // 0)
    except ZeroDivisionError as error:
        print("ZeroDivisionError", error)
    try:
        print(1 % 0)
    except ZeroDivisionError as error:
        print("ZeroDivisionError", error)


def check_float_division() -> None:
    for a, b in [(7.5, 2.0), (-7.5, 2.0), (7.5, -2.0), (1.0, 3.0)]:
        print(a // b, a % b, divmod(a, b), a / b)
    try:
        print(1.0 / 0.0)
    except ZeroDivisionError as error:
        print("ZeroDivisionError", error)


def check_range_errors() -> None:
    print(list(range(5, 0)), list(range(5, 0, -2)), len(range(0)), range(0) == range(5, 2), range(1, 7, 2) == range(1, 6, 2))
    try:
        range(1, 5, 0)
    except ValueError as error:
        print("ValueError", error)
    try:
        print(range(3)[5])
    except IndexError as error:
        print("IndexError", error)
    try:
        range(3).index(7)
    except ValueError as error:
        print("ValueError", error)


def check_deque_errors() -> None:
    empty: deque[int] = deque()
    try:
        empty.pop()
    except IndexError as error:
        print("IndexError", error)
    try:
        empty.popleft()
    except IndexError as error:
        print("IndexError", error)
    full: deque[int] = deque([1])
    try:
        full.remove(7)
    except ValueError as error:
        print("ValueError", error)


def check_date_errors() -> None:
    try:
        date(2023, 2, 29)
    except ValueError as error:
        print("ValueError", error)
    try:
        date(2024, 13, 1)
    except ValueError as error:
        print("ValueError", error)
    try:
        date.max + timedelta(days=1)
    except OverflowError as error:
        print("OverflowError", error)


check_list_searches()
check_tuple_unpacking()
check_int_division()
check_float_division()
check_range_errors()
check_deque_errors()
check_date_errors()
