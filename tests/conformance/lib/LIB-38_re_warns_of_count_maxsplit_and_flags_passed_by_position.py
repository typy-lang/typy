# typy-test: LIB-38, LIB-35
# typy-expect: accepted
# typy-python: 3.13
import re
import warnings

with warnings.catch_warnings(record=True) as seen:
    warnings.simplefilter("always")
    print(re.sub("a", "b", "aaa", 1))
    print(re.subn("a", "b", "aAa", 2, re.I))
    print(re.split(",", "a,b,c", 1))
    print(re.split(",", "a,B,c", 1, re.I))
    print(re.sub("a", "b", "aaa", count=2), re.split(",", "a,b", maxsplit=1, flags=0))
    print(re.compile("a").sub("b", "aaa", 1), re.compile(",").split("a,b,c", 1))
    for message in seen:
        print(message.category.__name__, message.message, message.lineno)
try:
    re.sub("a", "b", "aaa", 1, count=2)
except TypeError as error:
    print("TypeError", error)
try:
    re.sub("a", "b", "aaa", 1, 0, flags=0)
except TypeError as error:
    print("TypeError", error)
try:
    re.sub("a", "b", "aaa", 1, 0, 3)
except TypeError as error:
    print("TypeError", error)
try:
    re.split(",", "a", 1, 0, 3, 4)
except TypeError as error:
    print("TypeError", error)
print(re.sub("x", "y", "xx", 1))
