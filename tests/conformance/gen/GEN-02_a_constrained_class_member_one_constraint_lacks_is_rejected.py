# typy-test: GEN-02
# typy-expect: rejected E0412 at 8:27
class Text[S: (str, bytes)]:
    def __init__(self, value: S) -> None:
        self.value = value

    def decimal(self) -> bool:
        return self.value.isdecimal()


print(Text("12").decimal())
