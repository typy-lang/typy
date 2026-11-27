# typy-test: CLS-53
# typy-expect: rejected E0404 at 5:9
# `os.fspath` raises `TypeError` for a path object whose `__fspath__` gives other than text.
class Place:
    def __fspath__(self) -> int:
        return 3
