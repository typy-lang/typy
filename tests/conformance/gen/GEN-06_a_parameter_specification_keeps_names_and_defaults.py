# typy-test: GEN-06
# typy-expect: accepted
# `**P` stands for the parameters of a function, with their names, how a call passes them and
# their defaults: a function that passes on `*args: P.args, **kwargs: P.kwargs`, a decorator
# that returns `Callable[P, R]`, `Concatenate` before `P`, and a class over `P`.
from collections.abc import Callable
from typing import Concatenate


def call[**P, R](function: Callable[P, R], *args: P.args, **kwargs: P.kwargs) -> R:
    return function(*args, **kwargs)


def logged[**P, R](function: Callable[P, R]) -> Callable[P, R]:
    def inner(*args: P.args, **kwargs: P.kwargs) -> R:
        print("calling")
        return function(*args, **kwargs)

    return inner


def with_prefix[**P](function: Callable[Concatenate[str, P], str]) -> Callable[P, str]:
    def inner(*args: P.args, **kwargs: P.kwargs) -> str:
        return function(">", *args, **kwargs)

    return inner


class Task[**P, R]:
    def __init__(self, function: Callable[P, R]) -> None:
        self.function = function
        self.runs = 0

    def run(self, *args: P.args, **kwargs: P.kwargs) -> R:
        self.runs += 1
        return self.function(*args, **kwargs)


def add(a: int, b: int = 1, *, scale: int = 1) -> int:
    return (a + b) * scale


@logged
def greet(name: str, punctuation: str = "!") -> str:
    return f"hello {name}{punctuation}"


@with_prefix
def tagged(prefix: str, text: str, times: int = 1) -> str:
    return prefix + text * times


print(call(add, 2), call(add, 2, b=5), call(add, 1, 2, scale=3))
print(greet("ada"), greet("bob", punctuation="?"), greet(name="cy"))
print(tagged("ab"), tagged("ab", times=2))
task = Task(add)
print(task.run(3), task.run(3, scale=5), task.runs)
