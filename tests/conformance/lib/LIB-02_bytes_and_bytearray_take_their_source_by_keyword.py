# typy-test: LIB-02
# typy-expect: accepted
# `bytes` and `bytearray` take their source by keyword as well as by position, and a text
# with its encoding.
print(bytes(source=b"ab"), bytes(source=[104, 105]), bytearray(source=b"cd"))
print(bytes(source="xy", encoding="ascii"), bytearray(source="z", encoding="utf-8"))
print(bytes(source="\u00e9", encoding="ascii", errors="replace"))
