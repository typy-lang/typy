# typy-test: GEN-06
# typy-expect: accepted
# `*Ts` stands for any number of types: those of the arguments `*args: *Ts` takes, the items
# of a tuple around other items, and the parameters of a `Callable`, in a function or a class,
# which is named with the types, as `Record[int, str]`.
from collections.abc import Callable


def pack[*Ts](*args: *Ts) -> tuple[*Ts]:
    return args


def apply[*Ts, R](function: Callable[[*Ts], R], *args: *Ts) -> R:
    return function(*args)


def head_and_rest[T, *Ts](values: tuple[T, *Ts]) -> tuple[*Ts]:
    return values[1:]


def last[T, *Ts](values: tuple[*Ts, T]) -> T:
    return values[-1]


def first_of[*Ts, R](function: Callable[[int, *Ts], R], *args: *Ts) -> R:
    return function(0, *args)


def describe(number: int, text: str) -> str:
    return f"{number}:{text}"


def show(number: int, text: str, flag: bool) -> str:
    return f"{number} {text} {flag}"


class Record[*Ts]:
    def __init__(self, *values: *Ts) -> None:
        self.values = values

    def items(self) -> tuple[*Ts]:
        return self.values


class Tagged[T, *Ts]:
    def __init__(self, tag: T, *values: *Ts) -> None:
        self.tag = tag
        self.values = values


def first_of_record[*Ts](record: Record[int, *Ts]) -> int:
    return record.items()[0]


def tag_of[T, *Ts](tagged: Tagged[T, *Ts]) -> T:
    return tagged.tag


print(pack(1, "a", 2.5), pack(), apply(describe, 3, "x"), head_and_rest((1, "b", 3.0)))
print(last((1, "x")), last((2.5,)), first_of(show, "a", True), len(pack(1, 2, 3)))
record: Record[int, str] = Record(1, "two")
empty: Record[()] = Record()
print(record.items(), len(record.items()), empty.items(), first_of_record(record))
print(tag_of(Tagged("x", 1, 2.5)), Tagged(3).values)
