# typy-test: LIB-33
# typy-expect: accepted
# A copy of an instance is a new instance of its class, made without `__init__`, whose
# attributes are the original's, or for a deep copy their copies; so are copies of a named
# tuple, a dataclass, an instance of a generic class, a class derived from list or dict, and an
# exception, whose copy has its arguments.
import copy
from dataclasses import dataclass
from typing import NamedTuple


class Point:
    def __init__(self, x: int, tags: list[str]) -> None:
        print("init", x)
        self.x = x
        self.tags = tags


point = Point(1, ["a"])
shallow = copy.copy(point)
deep = copy.deepcopy(point)
shallow.tags.append("b")
deep.tags.append("c")
print(type(shallow).__name__, shallow.x, point.tags, deep.tags)


class Pair(NamedTuple):
    left: int
    right: list[int]


pair = Pair(1, [2])
pair_copy = copy.deepcopy(pair)
pair_copy.right.append(3)
print(pair, pair_copy)


@dataclass(frozen=True)
class Frozen:
    items: list[int]


frozen = Frozen([1])
frozen_copy = copy.deepcopy(frozen)
frozen_copy.items.append(2)
print(frozen, frozen_copy, frozen == frozen_copy)


class Box[T]:
    def __init__(self, value: T) -> None:
        self.value = value

    def get(self) -> T:
        return self.value


box = Box([1])
box_copy = copy.deepcopy(box)
box_copy.value.append(2)
print(box.value, box_copy.value, type(box_copy).__name__)
reader = box.get
bound_copy = copy.copy(reader)
bound_deep = copy.deepcopy(reader)
box.value.append(5)
print(bound_copy(), bound_deep())


class Tags(list[str]):
    def __init__(self, owner: str) -> None:
        super().__init__()
        self.owner = owner


tags = Tags("me")
tags.append("a")
tags_copy = copy.copy(tags)
tags_copy.append("b")
print(type(tags_copy).__name__, tags_copy, tags_copy.owner, tags)


class Scores(dict[str, list[int]]):
    def __init__(self, label: str) -> None:
        super().__init__()
        self.label = label


scores = Scores("s")
scores["x"] = [1]
scores_copy = copy.deepcopy(scores)
scores_copy["x"].append(2)
print(type(scores_copy).__name__, scores_copy, scores_copy.label, scores)


class Problem(Exception):
    def __init__(self, message: str) -> None:
        super().__init__(message)
        self.seen = [len(message)]


problem = Problem("bad")
problem_copy = copy.copy(problem)
problem_deep = copy.deepcopy(problem)
problem_copy.seen.append(1)
problem_deep.seen.append(2)
print(type(problem_copy).__name__, problem_copy.args, problem.seen, problem_deep.seen)
print(repr(copy.deepcopy(ValueError("x", [1]))), repr(copy.copy(KeyError("k"))))
window = slice(1, 5, 2)
print(copy.copy(window), copy.deepcopy(window) == window)
