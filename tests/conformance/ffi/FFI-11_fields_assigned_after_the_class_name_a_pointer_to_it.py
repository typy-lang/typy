# typy-test: FFI-11
# typy-expect: accepted
import ctypes


class Node(ctypes.Structure):
    pass


Node._fields_ = [("value", ctypes.c_int), ("next", ctypes.POINTER(Node))]
first = Node(1, None)
second = Node(2, ctypes.pointer(first))
print(second.next.contents.value, ctypes.sizeof(Node), bool(first.next))
