from typing import TypedDict


class Movie(TypedDict):
    name: str
    year: int


def label(movie: Movie) -> str:
    return f"{movie['name']} ({movie['year']})"
