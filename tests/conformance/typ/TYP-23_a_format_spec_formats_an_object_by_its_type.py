# typy-test: TYP-23
# typy-expect: accepted
# A format specification formats a value held as `object` as its own type does.
held: object = 7
ratio: object = 0.125
print(f"{held:03}", f"{ratio:.1%}", f"{held!r:>4}")
