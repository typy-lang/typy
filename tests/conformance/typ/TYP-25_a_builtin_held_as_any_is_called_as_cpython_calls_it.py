# typy-test: TYP-25
# typy-expect: accepted
# A built-in function, a built-in type, a built-in exception class and a method of a built-in
# type held as `Any` are called as CPython calls them: with their keywords, one iterable or
# several values for `max`, and a bound method with its value first (ADR-0129).
from typing import Any

size: Any = len
print(size([1, 2, 3]), size)
absolute: Any = abs
print(absolute(-4))
upper: Any = str.upper
print(upper("abc"))
bound: Any = "abc".upper
print(bound())
items = [3, 1]
add: Any = items.append
add(7)
print(items)
arrange: Any = items.sort
arrange(reverse=True)
print(items)
arrange(key=lambda item: item % 3)
print(items)
order: Any = sorted
print(order([3, 1, 2], reverse=True), order(["bb", "a"], key=len))
largest: Any = max
print(largest(3, 9, 4), largest([1, 5]), largest([], default="none"))
show: Any = print
show(1, 2, sep="-")
split: Any = "a b c".split
print(split())
replace: Any = str.replace
print(replace("aaa", "a", "b"))
power: Any = pow
print(power(2, 10), power(2, 10, 1000))
rounding: Any = round
print(rounding(2.567, 2))

whole: Any = int
print(whole("12") + 1, whole(), whole("ff", 16), whole)
real: Any = float
print(real("2.5"), real(3))
text: Any = str
print(text(42), repr(text()))
listing: Any = list
print(listing((1, 2)), listing())
mapping: Any = dict
print(mapping(a=1), mapping([("x", 2)]), mapping({"k": 3}, z=4))
truth: Any = bool
print(truth(0), truth("x"))
span: Any = range
print(list(span(3)), list(span(1, 7, 2)))
group: Any = set
print(sorted(group([3, 1, 3])))
row: Any = tuple
print(row([1, 2]))
kind = type(5)
held: Any = kind
print(held("7"))
problem: Any = ValueError
error = problem("bad", 2)
print(type(error).__name__, error)
