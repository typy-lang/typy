# typy-test: LIB-33
# typy-expect: rejected E0404 at 6:9


class Node:
    def __copy__(self) -> int:
        return 1
