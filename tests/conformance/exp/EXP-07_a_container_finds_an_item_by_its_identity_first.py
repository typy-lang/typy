# typy-test: EXP-07
# typy-expect: accepted
# A container finds an item by its identity before `==`, as CPython does: a NaN stored once is
# found where it is, and so is an instance whose `__eq__` is false, while `==` alone still
# says a NaN differs from itself.
class Never:
    def __eq__(self, other: object) -> bool:
        return False


x = float("nan")
items = [x, 1.0]
table = {x: 1}
table[x] = 2
print(x in items, items == [x, 1.0], items.count(x), items.index(x), x in {x}, len(table))
print((x,) == (x,), x in (x, 2.0), (x, 1) < (x, 2), x == x, x != x)
never = Never()
group = [never]
print(never in group, group == [never], group.count(never), (never,) == (never,))
print(never == never, never in (never, never), x in [float("inf")], items.count(2.0))
objects: list[object] = [x, never]
print(x in objects, never in objects, objects.count(x), objects.index(never))
