# typy-test: GEN-14
# typy-expect: rejected E0402 at 14:9
# An attribute not typed by a type parameter keeps its type through the narrowed value.
class Box[T]:
    def __init__(self, item: T, count: int) -> None:
        self.item = item
        self.count = count


def look(value: object) -> None:
    if isinstance(value, Box):
        print(value.item)
        print(value.count + 1)
        value.count = "many"


look(Box(1, 2))
