# typy-test: GEN-19
# typy-expect: accepted
import shelf
from shelf import Stack

numbers: shelf.Stack[int] = shelf.Stack()
numbers.push(3)
words: Stack[str] = Stack()
words.push("a")
print(numbers.items, words.items)
