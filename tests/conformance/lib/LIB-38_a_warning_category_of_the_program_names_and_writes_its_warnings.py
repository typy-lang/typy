# typy-test: LIB-38, CLS-03
# typy-expect: accepted
import warnings


class Plain(UserWarning):
    def __str__(self) -> str:
        return "plain text"




warnings.warn("x", Plain)
