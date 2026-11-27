# typy-test: FUN-05
# typy-expect: accepted
# A module variable that holds a function value is called through its module.
import helper

print(helper.size("abc"), helper.scale(21))
