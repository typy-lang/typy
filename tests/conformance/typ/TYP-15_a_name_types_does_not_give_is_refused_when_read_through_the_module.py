# typy-test: TYP-15
# typy-expect: rejected E0425 at 7:11
# A name of `types` that TyPy does not give is refused as `from types import name` refuses
# it, whether the program imports it or reads it through the module.
import types

n = types.SimpleNamespace(a=1)
