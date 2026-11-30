# typy-test: LIB-40
# typy-expect: rejected E0404 at 5:21
# `range.index` looks for an `int`, as typeshed types it.
numbers = range(3)
print(numbers.index("a"))
