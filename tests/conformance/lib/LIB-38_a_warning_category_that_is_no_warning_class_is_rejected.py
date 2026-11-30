# typy-test: LIB-38
# typy-expect: rejected E0404 at 6:22
# The category of `warnings.warn` is a class derived from `Warning`, as typeshed types it.
import warnings

warnings.warn("old", int)
