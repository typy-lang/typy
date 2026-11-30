# typy-test: CLS-07
# typy-expect: accepted
# A comparison method that holds the other operand as a union of values, not as an object,
# orders a sort and compares items of lists, as CPython does.
class Grade:
    def __init__(self, points: int) -> None:
        self.points = points

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Grade) and other.points == self.points

    def __ne__(self, other: object) -> bool:
        return not self == other

    def __lt__(self, other: "int | float | Grade") -> bool:
        if isinstance(other, Grade):
            return self.points < other.points
        return self.points < other

    def __repr__(self) -> str:
        return f"Grade({self.points})"


grades = [Grade(3), Grade(1), Grade(2)]
print(sorted(grades), Grade(1) < 2, Grade(3) < 2.5, Grade(1) < Grade(2), min(grades), [Grade(1)] < [Grade(2)])
