# typy-test: LIB-50
# typy-expect: rejected E0201 at 7:39
import warnings


def deep() -> None:
    warnings.warn("three", stacklevel=3)
