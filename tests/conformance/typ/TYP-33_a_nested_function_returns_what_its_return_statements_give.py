# typy-test: TYP-33
# typy-expect: accepted
class Counter:
    def __init__(self) -> None:
        self.count = 0

    def tally(self, words: list[str]) -> list[str]:
        def shout(word: str):
            self.count += 1
            return word.upper() + "!"

        return [shout(word) for word in words]


def summary(values: list[int]):
    def stats():
        return (min(values), max(values), sum(values) / len(values))

    def describe(low: int, high: int):
        def width():
            return high - low

        if width() > 5:
            return f"wide {width()}"
        return None

    def note(text: str):
        print("note:", text)

    low, high, mean = stats()
    note(f"{low}..{high}")
    return describe(low, high), round(mean, 2)


def running():
    total = 0

    def add(value: int):
        nonlocal total
        total += value
        return total

    return [add(step) for step in range(4)]


def relabelled() -> str:
    label = "x"

    def read():
        return label * 2

    label = "y"
    return read()


counter = Counter()
print(counter.tally(["a", "b"]), counter.count)
print(summary([3, 9, 4]), summary([1, 2]), running(), relabelled())
