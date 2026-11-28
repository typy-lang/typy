# typy-test: TYP-37
# typy-expect: accepted
from typing import TypeGuard


class Words:
    @classmethod
    def is_word(cls, value: object) -> TypeGuard[str]:
        return isinstance(value, str) and value.isalpha()


class Loud(Words):
    pass


item: object = "abc"
if Words.is_word(item):
    print(item.upper())
if Loud.is_word(item):
    print(item.title())
other: object = 5
if Loud().is_word(other):
    print(other.upper())
else:
    print("no")
