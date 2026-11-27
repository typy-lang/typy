# typy-test: CLS-25
# typy-expect: rejected E0402 at 14:5
from typing import ClassVar


class Base:
    x: ClassVar[int] = 1

    def shown(self) -> str:
        return str(self.x)


class Other(Base):
    x = "text"


print(Base().shown(), Other().shown())
