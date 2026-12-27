import collections
from typing import Sequence

x = a = b = 1


def f(a=None, b=None, c=None, d=None, e=None, g=None):
    if g is None:
        g = [x for x in a]
    if b is None:
        b = {}
    if a is None:
        a = []
    if e is None:
        e = collections.deque()
    if d is None:
        d = list()
    if c is None:
        c = set()
    pass


def immutable(a: Sequence[int] = [], b: tuple = (), c=(), d=frozenset(), e=None):
    if e is None:
        e = bytearray()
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
raise AssertionError()
raise AssertionError("message")
assert 0
