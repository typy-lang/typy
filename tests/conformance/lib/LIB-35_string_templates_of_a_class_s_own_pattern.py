# typy-test: LIB-35
# typy-expect: accepted
# A Template subclass may give its own delimiter, idpattern, braceidpattern, flags or pattern,
# which a template of the class reads its placeholders by, as CPython compiles them.
from string import Template


class Percent(Template):
    delimiter = "%"


class Dotted(Template):
    idpattern = r"[a-z][._a-z0-9]*"


class Braced(Template):
    braceidpattern = r"[^}]+"


class Exact(Template):
    flags = 0


class Own(Template):
    pattern = r"""
    @(?:
      (?P<escaped>@) |
      (?P<named>[a-z]+) |
      <(?P<braced>[a-z ]+)> |
      (?P<invalid>)
    )
    """


print(Percent("%name has %% and $dollar").substitute(name="n"))
print(Dotted("$user.name is $user.id").substitute({"user.name": "a", "user.id": "7"}))
print(Braced("${a b} and $c").substitute({"a b": 1, "c": 2}))
print(Exact("$Name $name").safe_substitute(name="lower"), Template("$Name").safe_substitute(name="x"))
print(Own("@x @@ @<a b> @").safe_substitute({"x": "1", "a b": "2"}), Own("@q @<r s>").get_identifiers())
print(Own("@").is_valid(), Percent("%").is_valid(), Dotted("$a.b $c").get_identifiers())
try:
    Own("line\n  @ bad").substitute({"x": 1})
except ValueError as error:
    print("ValueError", error)
