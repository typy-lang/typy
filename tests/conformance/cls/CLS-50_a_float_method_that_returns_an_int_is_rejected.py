# typy-test: CLS-50
# typy-expect: rejected E0404 at 7:9
# `float()` returns a float, so `__float__` that returns an int is refused.


class Cents:
    def __float__(self) -> int:
        return 1
