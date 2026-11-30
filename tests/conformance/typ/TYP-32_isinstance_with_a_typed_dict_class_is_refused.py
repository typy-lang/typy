# typy-test: TYP-32
# typy-expect: rejected E0401 at 11:33
# CPython raises TypeError: TypedDict does not support instance and class checks.
from typing import TypedDict


class Movie(TypedDict):
    name: str


print(isinstance({"name": "x"}, Movie))
