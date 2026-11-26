class Maker:
    @classmethod
    def make[U](cls, extra: U) -> list[U]:
        print("Maker makes", cls.__name__)
        return [extra]


def build(item: Maker) -> list[int]:
    return item.make(1)
