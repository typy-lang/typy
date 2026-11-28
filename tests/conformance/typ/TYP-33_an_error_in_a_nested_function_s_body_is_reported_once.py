# typy-test: TYP-33
# typy-expect: rejected E0205 at 5:24
def outer(count: int) -> int:
    def broken():
        return count + missing

    return broken()


print(outer(1))
