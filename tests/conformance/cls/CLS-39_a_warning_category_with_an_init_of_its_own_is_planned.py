# typy-test: CLS-39
# typy-expect: rejected E0201 at 6:1
import warnings


class Coded(UserWarning):
    def __init__(self, text: str, code: int) -> None:
        super().__init__(text)
        self.code = code


warnings.warn(Coded("x", 1))
