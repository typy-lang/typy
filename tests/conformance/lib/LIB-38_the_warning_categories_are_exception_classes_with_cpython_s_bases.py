# typy-test: LIB-38, EXC-02
# typy-expect: accepted
categories: list[type[Warning]] = [
    UserWarning, DeprecationWarning, PendingDeprecationWarning, SyntaxWarning,
    RuntimeWarning, FutureWarning, ImportWarning, UnicodeWarning, BytesWarning,
    ResourceWarning, EncodingWarning,
]
for category in categories:
    print(category.__name__, issubclass(category, Warning), issubclass(category, Exception))
try:
    raise DeprecationWarning("old", 2)
except Warning as error:
    print(type(error).__name__, error, error.args, repr(error))


class Mine(UserWarning):
    pass


try:
    raise Mine("custom")
except UserWarning as error:
    print(type(error).__name__, isinstance(error, Warning), str(error))
print(issubclass(Warning, Exception), issubclass(Warning, ValueError))
