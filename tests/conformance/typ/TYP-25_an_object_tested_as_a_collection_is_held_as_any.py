# typy-test: TYP-25
# typy-expect: accepted
# An `object` a test finds to be a list, a dict or a set is held as `Any` in the branch, so
# its operations bind to the collection it is, which stays the same object (TYP-25).


def show(value: object) -> None:
    if isinstance(value, list):
        value.append(4)
        print(len(value), value[0], value)
    elif isinstance(value, (dict, set)):
        print("mapping or set", len(value))
    elif isinstance(value, int):
        print("int", value + 1)


items = [1, 2, 3]
show(items)
print(items)
show({"a": 1})
show({5})
show(7)
