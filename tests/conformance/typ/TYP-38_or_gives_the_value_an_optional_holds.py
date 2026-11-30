# typy-test: TYP-38
# typy-expect: accepted
# `a or b` gives `b` when `a` is None, so it has the type `a` holds when `b` is never
# None, as mypy types it; an empty display after the optional takes its type.


class Settings:
    def __init__(self) -> None:
        self.name: str | None = None
        self.ports: list[int] | None = None
        self.retries: int | None = None


def describe(settings: Settings) -> str:
    ports = settings.ports or []
    name = (settings.name or "default").upper()
    retries = (settings.retries or 0) + 1
    return f"{name} {sum(ports)} {retries}"


def first_given(first: str | None, second: str | None) -> str:
    return first or second or "none"


settings = Settings()
print(describe(settings), first_given(None, None))
settings.name = "web"
settings.ports = [80, 443]
settings.retries = 2
print(describe(settings), first_given(None, "b"), first_given("a", "b"))
settings.name = ""
settings.ports = []
settings.retries = 0
print(describe(settings), first_given("", None))
