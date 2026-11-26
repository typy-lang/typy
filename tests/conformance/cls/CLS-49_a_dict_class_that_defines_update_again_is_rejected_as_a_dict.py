# typy-test: CLS-49
# typy-expect: rejected E0404 at 14:6
# Typed code that holds a value as a `dict` runs the dict's own `update`, so an instance of a
# class that defines it again is not held where a `dict` is declared.
class Tally(dict[str, int]):
    def update(self, word: str) -> None:
        self[word] = self.get(word, 0) + 1


def size(counts: dict[str, int]) -> int:
    return len(counts)


size(Tally())
