# typy-test: CLS-44
# typy-expect: accepted
# A __repr__ or __str__ an enum class defines replaces the one Enum gives, and str() and
# format() of a plain enum read the class's own __str__.
from enum import Enum, IntFlag


class Color(Enum):
    RED = 1
    GREEN = 2

    def __repr__(self) -> str:
        return "Color(" + self.name.lower() + ")"


class Mode(Enum):
    READ = "r"

    def __str__(self) -> str:
        return "mode " + self.value


class Bits(IntFlag):
    A = 1
    B = 2

    def __repr__(self) -> str:
        return "bits." + str(self.name)

    def __str__(self) -> str:
        return "bits " + str(self.value)


print(repr(Color.RED), Color.RED, [Color.GREEN], f"{Color.GREEN}")
print(repr(Mode.READ), Mode.READ, f"{Mode.READ}", [Mode.READ])
print(repr(Bits.A | Bits.B), Bits.A | Bits.B, [Bits.B], str(Bits.A))
