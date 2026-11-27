# typy-test: MOD-18
# typy-expect: accepted
import os
import sys
import time

print(os.sep, time.time() > 0, sys.maxsize > 0)
