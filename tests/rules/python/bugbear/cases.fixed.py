import collections
from typing import Sequence

x = a = b = 1


def f(a=[], b={}, c=set(), d=list(), e=collections.deque(), g=[x for x in a]):
    pass


def immutable(a: Sequence[int] = [], b: tuple = (), c=(), d=frozenset(), e=bytearray()):
    pass


getattr(x, "name")
getattr(x, "__private")
getattr(x, "class")
getattr(x, "name", None)
setattr(x, "name", 1)
y = setattr(x, "name", 1)
setattr(x, "class", 1)
zip(a, b)
zip(a)
zip(a, b, strict=True)
try:
    pass
except ValueError:
    pass
except (ValueError, TypeError):
    pass
except KeyError:
    pass
except OSError as e:
    pass
except (EOFError  # why
    ,):
    pass
assert False
assert False, "message"
assert 0
