# typy-test: TYP-23
# typy-expect: accepted
# Two collections passed as `object` compare item by item, as CPython compares them, when
# their items are of different types.
def same(left: object, right: object) -> None:
    print(left == right, left != right)


same(["a"], [1])
same([1, 2], [1.0, 2.0])
same({"a": 1}, {"a": 1.5})
same({"a": 1}, {"a": True})
same({1}, {"x"})
same({1, 2}, {1.0, 2.0})
same({1: "a"}, {1.0: "a"})
same({True: 1}, {1: 1})
same({2.5}, {2})
