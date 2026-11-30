# typy-test: LIB-39
# typy-expect: rejected E0404 at 5:17
# A search of `bytes` takes `bytes` or an `int` byte, and no other type.
data = b"abc"
print(data.find(1.5))
