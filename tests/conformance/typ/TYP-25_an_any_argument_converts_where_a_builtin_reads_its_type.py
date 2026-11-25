# typy-test: TYP-25
# typy-expect: accepted
# An `Any` value passed where a built-in or a method of a built-in type reads a typed
# argument converts to that type when the program runs: `pow` with a modulus, `slice`, `split`,
# `format`, `round`, a dict key, the options of `print`, `enumerate`, `zip` and `sort`; one
# affix or a tuple of them, and `Any` items joined as text (TYP-25).
from typing import Any

base: Any = 3
exponent: Any = 4
modulus: Any = 5
print(pow(base, exponent, modulus))
part = slice(base, exponent)
print(part, [0, 1, 2, 3, 4, 5][part])
comma: Any = ","
print("a,b,c".split(comma))
print("abc".startswith(comma), "x,y".partition(comma))
spec: Any = ">6"
print(format(12, spec))
print(round(2.567, base - 1))
counts: dict[str, int] = {"k": 1}
key: Any = "k"
print(counts[key])
counts[key] = 5
print(counts)
nothing: Any = None
empty: list[int] = []
print(next(iter(empty), nothing))
print(list(enumerate("ab", base)))
print(list(zip([1], [2], strict=base == 3)))
numbers = [3, 1, 2]
numbers.sort(reverse=base == 3)
print(numbers)
data = bytearray(b"ab")
extra: Any = b"cd"
data.extend(extra)
print(data)
words: Any = ["a", "b"]
print("-".join(words), "+".join([word for word in words]))
prefixes: Any = ("q", "a")
print("abc".startswith(prefixes), "abc".endswith(("x", "c")))
start: Any = b"a"
print(b"abc".startswith(start), b"abc".endswith((b"x", b"c")))
separator: Any = "+"
print(1, 2, sep=separator)
two: Any = 2
ten: Any = 10
print(two**ten, pow(two, ten), two**-1)
