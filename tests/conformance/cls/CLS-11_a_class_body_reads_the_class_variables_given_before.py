# typy-test: CLS-11
# typy-expect: accepted
# A class body reads a class variable an earlier statement gave a value by its bare name, as
# CPython looks it up in the class's namespace; a comprehension reads its first iterable there.
limit = 100


class Settings:
    values = [1, 2, 3]
    scale = 10
    doubled = [v * 2 for v in values]
    scaled = {v: v * 10 for v in values}
    evens = {v for v in values if v % 2 == 0}
    total = sum(v for v in values)
    first = values[0]
    size = len(values)
    label = f"{scale:>4}|{values[-1]}"
    bounded = min(scale * 3, limit) if scale > 1 else -scale
    flags = (scale > 5) and not (scale > 50)
    parts = values[1:] + [scale]
    keyed = dict(a=scale, b=size)
    pair = (scale, *values)
    picked = [scale, size][-1]
    limit = limit + 1


print(Settings.doubled, Settings.scaled, Settings.evens, Settings.total)
print(Settings.first, Settings.size, Settings.label, Settings.bounded, Settings.flags)
print(Settings.parts, Settings.keyed, Settings.pair, Settings.picked, Settings.limit, limit)
