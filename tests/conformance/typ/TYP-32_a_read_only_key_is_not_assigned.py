# typy-test: TYP-32
# typy-expect: rejected E0404 at 12:7
# typy-python: 3.13
from typing import ReadOnly, TypedDict


class Point(TypedDict):
    x: ReadOnly[int]


point: Point = {"x": 1}
point["x"] = 2
