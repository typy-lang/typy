# typy-test: TYP-33
# typy-expect: rejected E0204 at 4:9
def numbers() -> list[int]:
    def make():
        yield 1

    return list(make())


print(numbers())
