# typy-test: CLS-48
# typy-expect: rejected E0201 at 8:9
# Typed code that holds the instance as a dict runs the dict's own `__setitem__`, so a class
# derived from `dict` defining it again is refused, where CPython would call it.


class Logged(dict[str, int]):
    def __setitem__(self, key: str, value: int) -> None:
        print(key)
