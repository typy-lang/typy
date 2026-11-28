# typy-test: TYP-32, MOD-01
# typy-expect: accepted
import models


class Rated(models.Movie, total=False):
    rating: float


def best(films: list[Rated]) -> str:
    rated = [film for film in films if "rating" in film]
    top = max(rated, key=lambda film: film["rating"])
    return models.label(top)


films: list[Rated] = [
    {"name": "Heat", "year": 1995, "rating": 8.3},
    {"name": "Alien", "year": 1979},
    {"name": "Ran", "year": 1985, "rating": 8.2},
]
print(best(films), [film.get("rating") for film in films])
