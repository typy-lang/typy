# typy-test: CLS-05, CLS-16, CLS-27, CLS-44, TYP-32
# typy-expect: accepted
# Dataclasses, named tuples, enums and typed dicts give CPython's text, equality, ordering,
# hashing, lookups and errors.
from dataclasses import dataclass, field
from enum import Enum, Flag, IntEnum, auto
from typing import NamedTuple, TypedDict

@dataclass
class Point:
    x: int
    y: int = 0
    tags: list[str] = field(default_factory=list)


p = Point(1)
q = Point(1)
p.tags.append("a")
print(p, q, p == q, Point(1, 2) == Point(1, 2), q.tags == [])

@dataclass(frozen=True, order=True)
class Version:
    major: int
    minor: int = 0


versions = [Version(1, 2), Version(0, 9), Version(1, 0)]
print(sorted(versions), max(versions), Version(1) < Version(1, 1), hash(Version(1)) == hash(Version(1)), len({Version(1), Version(1, 0)}))

class Pair(NamedTuple):
    left: int
    right: str = "r"


pair = Pair(1)
print(pair, pair.left, pair[1], pair == (1, "r"), pair._replace(left=5), pair._asdict(), Pair._fields, len(pair))
a, b = pair
print(a, b, hash(pair) == hash((1, "r")), Pair(2, "x") < Pair(3, "a"))

class Color(Enum):
    RED = 1
    GREEN = 2
    BLUE = 3


print(Color.RED, repr(Color.GREEN), Color(3), Color["RED"], Color.RED.name, Color.RED.value, list(Color), len(Color))
print(Color.RED == Color.RED, Color.RED is Color(1), Color.RED != Color.BLUE, Color.BLUE in Color, hash(Color.RED) == hash(Color.RED))
try:
    Color(9)
except ValueError as error:
    print("ValueError", error)
try:
    Color["PINK"]
except KeyError as error:
    print("KeyError", error)

class Level(IntEnum):
    LOW = auto()
    HIGH = auto()


print(Level.LOW, Level.HIGH + 1, Level.LOW < Level.HIGH, int(Level.HIGH), sorted([Level.HIGH, Level.LOW]), Level(2))

class Perm(Flag):
    R = auto()
    W = auto()
    X = auto()


both = Perm.R | Perm.W
print(both, Perm.R in both, Perm.X in both, both & Perm.W, bool(Perm.R & Perm.X), list(both), ~Perm.R)

class Movie(TypedDict):
    name: str
    year: int


movie: Movie = {"name": "Alien", "year": 1979}
movie["year"] = 1980
print(movie, movie["name"], len(movie), "year" in movie, list(movie), movie == {"name": "Alien", "year": 1980})
made = Movie(name="Up", year=2009)
print(made, type(made).__name__)
