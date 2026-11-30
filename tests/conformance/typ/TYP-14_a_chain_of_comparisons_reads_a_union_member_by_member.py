# typy-test: TYP-14, EXP-06
# typy-expect: accepted
def check(value: int | str, limit: int) -> None:
    print(value == 1 == 1, 0 < 1 == value, value != "a" != "b")
    print(1 == value == 1, "a" == value != "b", value == value == value)
    if isinstance(value, int):
        print(0 <= value < limit, limit > value >= -1)


values: list[int | str] = [1, "a", 7, "b", 2]
for each in values:
    check(each, 5)
