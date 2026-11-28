# typy-test: TYP-32
# typy-expect: accepted
# typy-python: 3.13
from typing import NotRequired, ReadOnly, TypedDict


class Point(TypedDict):
    x: ReadOnly[int]
    y: ReadOnly[NotRequired[int]]
    label: str


def shifted(point: Point) -> int:
    return point["x"] + point.get("y", 0)


origin: Point = {"x": 0, "label": "origin"}
origin["label"] = "start"
print(shifted(origin), shifted({"x": 2, "y": 3, "label": "p"}), origin)
