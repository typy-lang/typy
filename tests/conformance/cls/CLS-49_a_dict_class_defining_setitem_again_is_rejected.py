# typy-test: CLS-49
# typy-expect: rejected E0201 at 9:9
# Typed code writes the items of an instance of a class derived from `dict` as the dict does,
# wherever it is held, so the class defining `__setitem__` again is refused, where CPython
# would call it.


class Logged(dict[str, int]):
    def __setitem__(self, key: str, value: int) -> None:
        print(key)
