# typy-test: TYP-13
# typy-expect: accepted
# An optional variable or attribute a tuple is unpacked into, or a loop's target, is `None`
# when its part of the value is, whatever the whole value is.
class Box:
    def __init__(self) -> None:
        self.value: float | None = 1.0
        self.count = 0


def pair(given: bool) -> tuple[float | None, int]:
    if given:
        return (2.5, 1)
    return (None, 2)


first, count = pair(False)
print(first is None, first, count)
first, count = pair(True)
print(first is None, first, count)
box = Box()
box.value, box.count = pair(False)
print(box.value is None, box.value, box.count)
values: list[float | None] = [None, 2.5]
item: float | None = 0.0
for item in values:
    print(item is None, item)
