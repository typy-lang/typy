# typy-test: DAT-09, DAT-16, LIB-03
# typy-expect: accepted
# Each method and operator of `dict` gives CPython's result: insertion order after deletes and
# updates, views, `get`, `pop`, `popitem`, `setdefault`, `update`, `|`, and the messages of
# the errors it raises.


def check_order_after_changes() -> None:
    table = {"b": 1, "a": 2, "c": 3}
    table["a"] = 20
    del table["b"]
    table["b"] = 10
    print(table, list(table), list(table.values()), list(table.items()))


def check_get_pop_setdefault() -> None:
    table = {"a": 1}
    print(table.get("a"), table.get("z"), table.get("z", 0), table.pop("a"), table.pop("z", -1), table)
    print(table.setdefault("k", 5), table.setdefault("k", 6), table)


def check_key_error() -> None:
    table = {"a": 1}
    try:
        print(table["missing"])
    except KeyError as error:
        print("KeyError", error)
    try:
        table.pop("missing")
    except KeyError as error:
        print("KeyError", error)
    try:
        del table["missing"]
    except KeyError as error:
        print("KeyError", error)


def check_popitem() -> None:
    table = {"a": 1, "b": 2}
    print(table.popitem(), table.popitem(), table)
    try:
        table.popitem()
    except KeyError as error:
        print("KeyError", error)


def check_update_and_or() -> None:
    table = {"a": 1, "b": 2}
    table.update({"b": 20, "c": 3})
    table.update([("d", 4)])
    print(table)
    print({"a": 1} | {"a": 2, "b": 3})
    merged = {"a": 1}
    merged |= {"b": 2}
    print(merged)


def check_views_live() -> None:
    table = {"a": 1, "b": 2}
    keys = table.keys()
    values = table.values()
    items = table.items()
    table["c"] = 3
    print(keys, values, items, len(keys), "a" in keys, 2 in values, ("b", 2) in items)


def check_view_set_ops() -> None:
    first = {"a": 1, "b": 2, "c": 3}
    second = {"b": 0, "d": 4}
    print(sorted(first.keys() & second.keys()), sorted(first.keys() | second.keys()), sorted(first.keys() - second.keys()))
    print(first.keys() == {"a", "b", "c"}, first.items() > {("a", 1)})


def check_constructors() -> None:
    print(dict(a=1, b=2), dict([("x", 1), ("y", 2)]), dict({"k": 0}), dict.fromkeys(["p", "q"], 0))
    print({n: n * n for n in range(4)}, dict(zip("ab", [1, 2])))


def check_copy_clear_equality() -> None:
    table = {"a": [1]}
    shallow = table.copy()
    shallow["a"].append(2)
    shallow["b"] = [3]
    print(table, shallow, table == {"a": [1, 2]}, {"a": 1, "b": 2} == {"b": 2, "a": 1})
    table.clear()
    print(table, len(table), bool(table))


def check_reversed_and_iteration() -> None:
    table = {"x": 1, "y": 2, "z": 3}
    print(list(reversed(table)), list(reversed(table.items())), [k + str(v) for k, v in table.items()])


def check_change_while_iterating() -> None:
    table = {"a": 1, "b": 2}
    try:
        for key in table:
            table[key + key] = 0
    except RuntimeError as error:
        print("RuntimeError", error)


def check_repr() -> None:
    none: dict[str, int] = {}
    print(repr({"a": 'q"', "b": "x"}), str({1: 1.5}), none)


check_order_after_changes()
check_get_pop_setdefault()
check_key_error()
check_popitem()
check_update_and_or()
check_views_live()
check_view_set_ops()
check_constructors()
check_copy_clear_equality()
check_reversed_and_iteration()
check_change_while_iterating()
check_repr()
