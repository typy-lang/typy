# typy-test: TYP-32
# typy-expect: accepted
from typing import NotRequired, Required, TypedDict


class Movie(TypedDict):
    name: str
    year: int


class Rated(Movie, total=False):
    rating: float
    tags: Required[list[str]]


class Card(TypedDict):
    title: str
    note: NotRequired[str]


def describe(movie: Movie) -> str:
    return f"{movie['name']} ({movie['year']})"


def main() -> None:
    first = Movie(name="Blade Runner", year=1982)
    second: Movie = {"name": "Alien", "year": 1979}
    print(first, second, describe(first), type(first).__name__)
    first["year"] = 1983
    print(first["year"] + 1, len(first), "name" in first, list(first))
    rated: Rated = {"name": "Heat", "year": 1995, "tags": ["crime"]}
    print(rated.get("rating"), rated.get("rating", 0.5), "rating" in rated)
    rated["rating"] = 8.3
    print(rated["rating"], rated["tags"][0], sorted(rated.keys()))
    print(describe(rated), rated == {"name": "Heat", "year": 1995, "tags": ["crime"], "rating": 8.3})
    card: Card = {"title": "Note"}
    card["note"] = "later"
    print(card, card.get("note"), card.pop("note"), card)
    copied = first.copy()
    copied["name"] = "Changed"
    print(first["name"], copied["name"], isinstance(first, dict))
    for key, value in second.items():
        print(key, value)
    print(card.setdefault("note", "again"), card)


main()
