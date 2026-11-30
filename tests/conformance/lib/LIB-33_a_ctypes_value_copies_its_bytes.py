# typy-test: LIB-33
# typy-expect: accepted
# A copy of a ctypes value holds a copy of its bytes, which it changes alone.
import copy
import ctypes

number = ctypes.c_int(5)
number_copy = copy.copy(number)
number_copy.value = 9
print(number.value, number_copy.value)
row = (ctypes.c_int * 3)(1, 2, 3)
row_copy = copy.deepcopy(row)
row_copy[0] = 7
print(list(row), list(row_copy))
ratio = ctypes.c_double(0.5)
print(copy.deepcopy(ratio).value)
