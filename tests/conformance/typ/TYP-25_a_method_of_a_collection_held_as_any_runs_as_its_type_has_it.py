# typy-test: TYP-25
# typy-expect: accepted
# A method of a list, a tuple, a dict or a set an `Any` value holds runs as CPython runs it:
# each argument is written as the collection's item kind takes it, or looked for as `==`
# compares it. A method the value's type does not have raises `AttributeError`. Errors
# whose message changed between CPython versions are printed by type only.
from typing import Any


def run(data: Any) -> None:
    data.append(4)
    data.extend([5, 6])
    data.insert(0, 0)
    print(data, data.pop(), data.pop(0), data.index(5), data.count(4))
    data.remove(4)
    data.reverse()
    copied = data.copy()
    data.sort()
    data.sort(reverse=True)
    print(data, copied)
    data.clear()
    print(data)


def table(data: Any) -> None:
    print(data.keys(), data.values(), data.items())
    print(data.get("a"), data.get("z"), data.get("z", 0))
    print(data.setdefault("c", 3), data.pop("a"), data.pop("q", None))
    data.update({"d": 4}, e=5)
    data.update([("f", 6)])
    print(data, data.popitem(), data.copy())
    data.clear()
    print(data)


def group(data: Any) -> None:
    data.add(4)
    data.discard(9)
    data.remove(1)
    print(data.union([7]), data.intersection({2, 3, 9}))
    print(data.difference([2]), data.symmetric_difference([3, 8]))
    print(data.issubset(range(10)), data.issuperset([2]), data.isdisjoint([0]))
    data.update([10])
    data.intersection_update(range(5))
    data.difference_update([2])
    data.symmetric_difference_update([1])
    print(data, data.copy() == data)


def fixed(data: Any) -> None:
    print(data.count(1), data.index(2))


run([1, 2, 3])
table({"a": 1, "b": 2})
group({1, 2, 3})
fixed((1, 2, 1))
words: Any = "a-b"
print(words.count("-"), words.index("b"))
raw: Any = bytearray(b"ab")
raw.append(99)
print(raw, raw.pop(), raw.count(b"a"))
for name in ["keys", "append"]:
    try:
        holder: Any = 5 if name == "keys" else (1, 2)
        if name == "keys":
            holder.keys()
        else:
            holder.append(3)
    except AttributeError as error:
        print(error)
try:
    run({1})
except AttributeError as error:
    print(error)
ints: Any = [1, 2]
for name in ["append", "pop", "index", "insert", "sort"]:
    try:
        if name == "append":
            ints.append()
        elif name == "pop":
            ints.pop(1, 2)
        elif name == "index":
            ints.index(9)
        elif name == "insert":
            ints.insert("a", 1)
        else:
            ints.sort(1)
    except (TypeError, ValueError) as error:
        print(name, type(error).__name__)
mapping: Any = {"a": 1}
try:
    mapping.update([("b", 2, 3)])
except ValueError as error:
    print(error)
try:
    mapping.pop("z")
except KeyError as error:
    print(repr(error))
members: Any = {1}
try:
    members.remove(5)
except KeyError as error:
    print(repr(error))
print(len(members.union(["x"])), "x" in members.union(["x"]), members)
