# typy-test: GEN-16
# typy-expect: rejected E0404 at 7:9
# A property is read with no value that could give its type parameter, so it takes the
# parameter's default, and one without a default is refused.
class Size:
    @property
    def value[T](self) -> int:
        return 1


print(Size().value)
