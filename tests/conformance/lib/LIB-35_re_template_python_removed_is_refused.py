# typy-test: LIB-35
# typy-expect: rejected E0425 at 6:10
# re.template, which Python 3.11 deprecated and 3.13 removed, is not given; re.compile is.
import re

print(re.template("a+"))
