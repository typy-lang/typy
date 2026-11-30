class Box[T]:
    def __init__(self, value: T) -> None:
        self.value = value


# The copy Box[str] this annotation names is made in the first look at the body.
last: Box[str] | None = None
