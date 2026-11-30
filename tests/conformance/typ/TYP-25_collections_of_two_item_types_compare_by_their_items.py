# typy-test: TYP-25
# typy-expect: accepted
# Two lists, two dicts or two sets compare item by item, as CPython compares them, also when
# one holds `Any` items and the other typed items, or the two hold items of different types.
from typing import Any


def same(left: Any, right: Any) -> None:
    print(left == right, left != right)


typed = [1, 2, 3]
words = {"a": 1}
numbers = {1, 2}
same([1, 2, 3], typed)
same(typed, [1, 2, 3])
same([1, "x"], [1, 2])
same(["a"], [1])
same({"a": 1}, words)
same(words, {"a": 1.0})
same(words, {"a": 1.5})
same({1, 2}, numbers)
same({1}, {"x"})
same((1, 2), (1, 2))
values: Any = {"a": 1, "b": 2}
print("a" in words, words.get("a"), values["a"])
holder: Any = words
print(holder["a"], "a" in holder, "z" in holder, holder == {"a": 1})
