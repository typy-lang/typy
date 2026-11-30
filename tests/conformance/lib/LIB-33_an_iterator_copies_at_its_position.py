# typy-test: LIB-33
# typy-expect: accepted
# A copy of an iterator goes on from where the original is, over the same sequence or over its
# deep copy; an iterator of a set or a dict copies to a list_iterator over the items it has
# left, and an exhausted iterator to an empty one of the type CPython gives.
import copy

numbers = [[1], [2], [3]]
items = iter(numbers)
next(items)
shallow = copy.copy(items)
deep = copy.deepcopy(items)
second = next(deep)
second.append(9)
print(type(shallow).__name__, list(shallow), list(items), numbers)
text = iter("h\u00e9llo")
next(text)
print(type(copy.copy(text)).__name__, list(copy.copy(text)))
counter = iter(range(3))
next(counter)
print(type(copy.copy(counter)).__name__, list(copy.copy(counter)), list(counter))
pairs = iter({"a": [1], "b": [2]}.items())
next(pairs)
left = copy.deepcopy(pairs)
print(type(left).__name__, list(left))
keys = iter({1: "x", 2: "y"})
next(keys)
print(type(copy.copy(keys)).__name__, list(copy.copy(keys)))
members = iter({5})
print(type(copy.copy(members)).__name__)
raw = iter(b"ab")
list(raw)
print(type(copy.copy(raw)).__name__, list(copy.copy(raw)))
word = iter("ab")
list(word)
print(type(copy.copy(word)).__name__)
