# typy-test: CLS-49
# typy-expect: accepted
# A class derived from `list` defines the list's methods and operators again.
from typing import Any


class Doubled(list[int]):
    def append(self, value: int) -> None:
        self.extend([value, value])

    def __add__(self, other: "Doubled") -> "Doubled":
        made = Doubled(self)
        made.extend(list(other))
        return made

    def __lt__(self, other: "Doubled") -> bool:
        return len(self) < len(other)

    def __str__(self) -> str:
        return f"Doubled of {len(self)}"


line = Doubled([1])
line.append(2)
other = Doubled()
other.append(3)
print(line, str(line), line + other, line < other, other < line, sorted(line), line[0])
dynamic: Any = other
dynamic.append(4)
print(dynamic, len(dynamic), dynamic < line)
