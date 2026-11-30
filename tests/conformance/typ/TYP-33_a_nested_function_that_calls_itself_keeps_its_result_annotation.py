# typy-test: TYP-33
# typy-expect: rejected E0204 at 4:9
def countdown(start: int) -> int:
    def down(step: int):
        return 0 if step == 0 else down(step - 1)

    return down(start)


print(countdown(3))
