# typy-test: TYP-36
# typy-expect: rejected E0435 at 6:23
from typing import Self


def first(nodes: list[Self]) -> None:
    print(len(nodes))
