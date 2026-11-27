# typy-test: LIB-50
# typy-expect: rejected E0201 at 10:9
import warnings


def old() -> None:
    warnings.warn("old", DeprecationWarning, stacklevel=2)


later = old
