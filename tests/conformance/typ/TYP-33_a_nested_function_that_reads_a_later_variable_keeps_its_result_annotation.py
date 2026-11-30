# typy-test: TYP-33
# typy-expect: rejected E0204 at 4:9
def later() -> int:
    def read():
        return value + 1

    value = 2
    return read()


print(later())
