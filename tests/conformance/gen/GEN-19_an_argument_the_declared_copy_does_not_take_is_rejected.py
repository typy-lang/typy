# typy-test: GEN-19
# typy-expect: rejected E0404 at 9:23
class Box[T]:
    def __init__(self, item: T) -> None:
        self.item = item


ints: Box[int] = Box(1)
words: Box[str] = Box(ints.item)
