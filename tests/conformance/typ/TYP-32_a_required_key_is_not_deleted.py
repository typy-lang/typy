# typy-test: TYP-32
# typy-expect: rejected E0404 at 12:11
from typing import TypedDict


class Movie(TypedDict):
    name: str
    year: int


movie: Movie = {"name": "Heat", "year": 1995}
del movie["year"]
