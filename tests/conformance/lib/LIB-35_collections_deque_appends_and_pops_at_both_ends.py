# typy-test: LIB-35
# typy-expect: accepted
from collections import deque

line: deque[int] = deque([1, 2, 3])
line.appendleft(0)
line.append(4)
print(line, len(line), line[0], line[-1], 2 in line, 9 in line)
print(line.popleft(), line.pop(), line)
line.rotate(1)
print(line)
line.rotate(-2)
print(line, list(line), line.copy() == line, bool(deque[int]()))
window: deque[str] = deque("abc", maxlen=2)
print(window, window.maxlen)
window.appendleft("z")
window.extend("xy")
print(window)
print(deque([1, 2]) == deque([1, 2]), deque([1, 2]) < deque([1, 3]), deque([1]) >= deque([1]))
print(line * 2, line + deque([9]))
line.extendleft([7, 8])
print(line, line.index(1), line.count(2))
line.remove(8)
line.insert(1, 5)
del line[0]
line[0] = 6
line.reverse()
line += [10]
print(line)
for failing in (deque[int]().pop, deque[int]().popleft):
    try:
        failing()
    except IndexError as error:
        print(error)
try:
    deque([1], 1).insert(0, 2)
except IndexError as error:
    print(error)
try:
    line[20]
except IndexError as error:
    print(error)
try:
    for item in line:
        line.append(item)
except RuntimeError as error:
    print(error)
