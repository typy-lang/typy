# typy-test: GEN-02
# typy-expect: accepted
class Text[S: (str, bytes)]:
    def __init__(self, value: S) -> None:
        self.value = value

    def head(self, count: int) -> S:
        return self.value[:count]

    def where(self, other: S) -> int:
        return self.value.find(other)


class Holder[S: (str, bytes)]:
    def __init__(self, value: S) -> None:
        self.value = value

    def text(self) -> Text[S]:
        return Text(self.value)


print(Text("abc").head(2), Text(b"abc").where(b"c"))
print(Holder("xyz").text().head(1), Holder(b"xyz").text().where(b"z"))
