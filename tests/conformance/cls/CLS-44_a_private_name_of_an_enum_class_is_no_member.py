# typy-test: CLS-44
# typy-expect: accepted
# A private name of an enum class's body, such as `__secret`, is a class variable and no
# member, as in CPython 3.11 and later.
import enum


class Color(enum.Enum):
    RED = 1
    GREEN = 2
    __secret = 3


print(len(Color), [member.name for member in Color], Color(2))
