# typy-test: CLS-12
# typy-expect: accepted
# A tuple of classes is a tuple of `type`, of any length or of a fixed one, as a class is a
# `type`.
kinds: tuple[type, ...] = (int, str, bytes)
pair: tuple[type, type] = (float, bool)
print([kind.__name__ for kind in kinds], pair[0].__name__, pair[1].__name__)
