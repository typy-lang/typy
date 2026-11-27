# typy-test: LIB-35
# typy-expect: rejected E0401 at 6:7
# A datetime takes a timedelta from it, or another datetime, as typeshed types `__sub__`.
from datetime import datetime

print(datetime(2024, 1, 1) - 3600)
