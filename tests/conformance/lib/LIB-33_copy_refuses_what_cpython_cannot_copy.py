# typy-test: LIB-33
# typy-expect: accepted
# A generator, a view of a dict, a module, `sys.version_info`, a file, a `ctypes` value that
# holds a pointer, a view of an OrderedDict and a SystemRandom generator cannot be copied, and
# raise CPython's exception; a deep copy that meets one frees the copies it made.
import copy
import ctypes
import random
import sys
from collections import OrderedDict
from collections.abc import Iterator


def numbers() -> Iterator[int]:
    yield 1


try:
    copy.copy(numbers())
except TypeError as error:
    print("TypeError", error)
table = {1: 2}
for view in (table.keys(), table.keys()):
    try:
        copy.deepcopy(view)
    except TypeError as error:
        print("TypeError", error)
try:
    copy.copy(table.values())
except TypeError as error:
    print("TypeError", error)
try:
    copy.deepcopy(table.items())
except TypeError as error:
    print("TypeError", error)
try:
    copy.deepcopy(sys)
except TypeError as error:
    print("TypeError", error)
try:
    copy.copy(sys.version_info)
except TypeError as error:
    print("TypeError", error)
with open("/dev/null") as handle:
    try:
        copy.copy(handle)
    except TypeError as error:
        print("TypeError", error)
number = ctypes.c_int(5)
try:
    copy.copy(ctypes.pointer(number))
except ValueError as error:
    print("ValueError", error)
try:
    copy.deepcopy(ctypes.c_char_p(b"text"))
except ValueError as error:
    print("ValueError", error)
ordered = OrderedDict(a=1)
try:
    copy.copy(ordered.keys())
except TypeError as error:
    print("TypeError", error)
try:
    copy.copy(random.SystemRandom())
except NotImplementedError as error:
    print("NotImplementedError", error)
mixed: list[object] = [[1], [2], numbers()]
try:
    copy.deepcopy(mixed)
except TypeError as error:
    print("TypeError", error)
