import pprint
from pprint import pprint as pp

a = b = c = f = 1

print(1)
print()
print("x", file=f)
print("x", file=None)
pprint.pprint(1)
pp(2)
pprint(3)
x = dict()
x = dict(a=1)
x = dict(**a)
x = dict(a, b=1)
x = list()
x = tuple()
x = list(a)
x = a.startswith("a") or a.startswith("b")
x = a.endswith("a") or a.endswith(("b", "c")) or c
x = a.startswith("a") or b.startswith("b")
x = a.startswith("a") and a.startswith("b")
x = a.startswith("a") or a.endswith("b")
if a:
    pass
else:
    x = 1


def f():
    """doc"""


class C:
    pass
