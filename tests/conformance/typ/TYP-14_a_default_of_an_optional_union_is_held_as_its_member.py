# typy-test: TYP-14
# typy-expect: accepted
# `True` as the default of `Zone | None | bool` is the union's `bool` member, as datetime's
# `replace` takes `tzinfo=True` to mean "keep the zone".
class Zone:
    def __init__(self, name: str) -> None:
        self.name = name


def pick(zone: Zone | None | bool = True) -> str:
    if isinstance(zone, bool):
        return f"kept {zone}"
    if zone is None:
        return "none"
    return zone.name


def label(value: str | None | int = "plain") -> str:
    return f"{value}"


print(pick(), pick(None), pick(Zone("UTC")), pick(False), label(), label(None), label(3))
