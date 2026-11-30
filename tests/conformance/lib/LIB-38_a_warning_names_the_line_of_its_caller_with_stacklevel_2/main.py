# typy-test: LIB-38
# typy-expect: accepted
import helper

for _ in range(2):
    helper.quiet()
    helper.runtime()
print("between")
helper.loud()
helper.loud()
