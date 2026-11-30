# typy-test: GEN-04, FUN-09
# typy-expect: accepted
from shapes import use


class Square:
    def area(self, scale: int, extra: int = 0) -> float:
        return 1.0 * scale + extra


print(use(Square()))
