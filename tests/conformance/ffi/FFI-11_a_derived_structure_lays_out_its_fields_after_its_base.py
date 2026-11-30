# typy-test: FFI-11
# typy-expect: accepted
import ctypes


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int), ("y", ctypes.c_int)]


class Point3(Point):
    _fields_ = [("z", ctypes.c_double)]


class Same(Point):
    pass


class Holder(ctypes.Structure):
    _fields_ = [("p", Point)]


point = Point3(1, 2, 3.5)
print(ctypes.sizeof(Point3), point.x, point.z, isinstance(point, Point), Point3(z=1.0, x=4).x)
print(ctypes.sizeof(Same), Same(3, 4).y)
holder = Holder()
holder.p = Point3(5, 6, 1.0)
print(holder.p.x)
