# typy-test: TYP-14
# typy-expect: accepted
# The default of a parameter whose type is a union, such as `x: float | int = 1.0`, is held
# as the member it is, also in a module whose code raises and catches exceptions.
def scaled(x: float | int = 1.0, y: str | int = "unit") -> str:
    return f"{x!r} {y!r}"


def ranged(start: int, stop: int | None = None) -> int:
    if stop is None:
        raise ValueError(f"no stop for {start}")
    return stop - start


print(scaled(), scaled(2), scaled(0.5, 3))
for call in [lambda: ranged(0), lambda: ranged(1, 4)]:
    try:
        print(call())
    except ValueError as error:
        print("ValueError", error)
