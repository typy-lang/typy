import warnings


def quiet() -> None:
    warnings.warn("in helper, not main", DeprecationWarning)


def loud() -> None:
    warnings.warn("loud is going away", DeprecationWarning, stacklevel=2)


def runtime() -> None:
    warnings.warn("helper runtime", RuntimeWarning)
