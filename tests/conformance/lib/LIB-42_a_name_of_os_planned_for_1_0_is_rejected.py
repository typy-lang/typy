# typy-test: LIB-42, LIB-07
# typy-expect: rejected E0201 at 5:10
import os

print(os.listdir("."))
