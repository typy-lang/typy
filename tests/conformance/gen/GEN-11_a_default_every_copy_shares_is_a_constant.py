# typy-test: GEN-11
# typy-expect: rejected E0408 at 7:22
# A default whose annotation names a type parameter of its class is shared by every copy, so
# a list there, which CPython would share among the instances of every type, is refused.
# Assigning it in `__init__` gives each instance its own.
class Box[T]:
    items: list[T] = []

    def __init__(self, item: T) -> None:
        self.item = item
