# typy-test: LIB-33
# typy-expect: accepted
# A shallow copy of a list, a dict, a set or a bytearray is a new container of the same items;
# an atomic value, such as an int, a str, a tuple or a range, is its own copy.
import copy

inner = [1]
numbers = [inner, [2]]
shallow = copy.copy(numbers)
shallow.append([3])
shallow[0].append(9)
print(numbers, shallow)
table = {"a": [1], "b": [2]}
table_copy = copy.copy(table)
table_copy["c"] = [3]
table_copy["a"].append(4)
print(table, table_copy)
tags = {"x", "y"}
tags_copy = copy.copy(tags)
tags_copy.add("z")
print(sorted(tags), sorted(tags_copy))
data = bytearray(b"ab")
data_copy = copy.copy(data)
data_copy.append(99)
print(data, data_copy)
print(copy.copy(5), copy.copy(2.5), copy.copy(True), copy.copy(None))
print(copy.copy("text"), copy.copy(b"raw"), copy.copy((1, "a")), copy.copy(range(3)))
maybe: int | None = 4
either: int | str = "e"
pair: tuple[int, list[str]] | None = (1, ["p"])
print(copy.copy(maybe), copy.copy(either), copy.copy(pair))
