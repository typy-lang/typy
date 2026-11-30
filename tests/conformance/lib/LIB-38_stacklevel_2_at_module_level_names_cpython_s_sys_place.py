# typy-test: LIB-38
# typy-expect: accepted
# typy-python: 3.13
import warnings

warnings.warn("top level", UserWarning, stacklevel=2)
with warnings.catch_warnings(record=True) as seen:
    warnings.simplefilter("always")
    warnings.warn("recorded at top level", stacklevel=2)
    print(seen[0].filename, seen[0].lineno, str(seen[0].message))
