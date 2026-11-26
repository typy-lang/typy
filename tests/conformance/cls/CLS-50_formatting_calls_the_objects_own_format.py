# typy-test: CLS-50
# typy-expect: accepted
from typing import Any


class Money:
    def __init__(self, cents: int) -> None:
        self.cents = cents

    def __format__(self, spec: str) -> str:
        if spec == "":
            return f"${self.cents / 100:.2f}"
        return f"${self.cents / 100:{spec}}"

    def __str__(self) -> str:
        return "Money"


class Plain:
    def __str__(self) -> str:
        return "plain"


class Fancy(Plain):
    def __format__(self, spec: str) -> str:
        return f"fancy[{spec}]"


class Tally(dict[str, int]):
    def __format__(self, spec: str) -> str:
        return f"tally of {len(self)}"


money = Money(1234)
base: Plain = Fancy()
held: Any = money
values: list[object] = [money, Plain(), Fancy()]
print(f"{money}", f"{money:.1f}", format(money, ">10.3f"), str(money))
print(f"{base}", f"{base:x}", f"{Plain()}", format(base, "y"), f"{held:.0f}", f"{held}")
print([f"{value}" for value in values], f"{Tally(a=1)}", f"{Tally():q}")
try:
    print(f"{Plain():x}")
except TypeError as error:
    print(error)
