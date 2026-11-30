# typy-test: LIB-01
# typy-expect: rejected E0404 at 4:17
data = b"ab"
print(str(data, encoding="ascii"))
