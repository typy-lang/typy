# typy-test: TYP-14, LEX-07
# typy-expect: accepted
# A value of a union of scalars, such as the `float | int` of `statistics.mean`, is formatted
# by the specification as the member it holds formats it, as CPython calls its `__format__`.
from statistics import mean


def pick(flag: bool) -> float | int:
    if flag:
        return 19 / 3
    return 3


for value in [pick(True), pick(False), mean([1, 2, 4]), mean([2, 4])]:
    print(f"{value:.5f}|{value:>8}|{value}|{format(value, '.2f')}|{value:+}")
words: list[int | str] = [7, "ab"]
for word in words:
    print(f"{word:>6}|{word!r:>6}|{word:<4}|")
