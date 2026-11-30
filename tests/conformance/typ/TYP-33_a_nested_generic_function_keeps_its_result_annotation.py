# typy-test: TYP-33
# typy-expect: rejected E0204 at 4:9
def outer() -> int:
    def first[T](values: list[T]):
        return values[0]

    return first([1, 2])


print(outer())
