# typy-test: MOD-19
# typy-expect: rejected E0201 at 12:7
# A module held in a class variable, as `pathlib.PurePath.parser` holds `os.path`, gives its
# attributes from 1.0; until then reading one is refused as planned.
import os.path


class Kind:
    parser = os.path


print(Kind.parser.sep)
