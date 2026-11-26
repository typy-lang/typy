# typy-test: GEN-12
# typy-expect: rejected E0404 at 8:7
# `Exception.__init__` takes any arguments, so none of them gives the type parameter.
class Failure[T](Exception):
    pass


raise Failure("text")
