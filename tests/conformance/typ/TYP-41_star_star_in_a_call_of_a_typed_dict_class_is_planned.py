# typy-test: TYP-41
# typy-expect: rejected E0201 at 11:13
from typing import TypedDict


class Movie(TypedDict):
    name: str


fields = {"name": "Heat"}
print(Movie(**fields))
