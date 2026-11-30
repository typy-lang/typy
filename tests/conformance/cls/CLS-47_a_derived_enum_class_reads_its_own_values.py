# typy-test: CLS-47
# typy-expect: accepted
from enum import Enum


class Described(Enum):
    def label(self) -> str:
        return self.name.lower() + "!"


class Fruit(Described):
    APPLE = "apple"
    PEAR = "pear"


print(Fruit.APPLE.label(), Fruit("pear"), Fruit.PEAR.value.upper(), list(Fruit))
