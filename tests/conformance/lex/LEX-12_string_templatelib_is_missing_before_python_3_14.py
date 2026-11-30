# typy-test: LEX-12
# typy-expect: rejected E0206 at 3:1
from string.templatelib import Template

print(Template("a"))
