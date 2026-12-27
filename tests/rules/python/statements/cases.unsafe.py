"""Docstring: not code for E402."""
from __future__ import division
from __future__ import not_a_feature
import os
__version__ = "1"
x = 1
import sys

break
continue
yield 1
await x


def f():
    class A:
        yield 1

    try:
        pass
    except:
        pass
    except ValueError:
        pass
    print >> sys.stderr, "x"


def g(l: "int", O=1, *I):
    l = 1
    if x: pass
    a = 1; b = 2;
    return {"k": 1, "k": 2, x: 1, x: 2}


class I:
    pass


def O():
    pass





*a, *b = range(3)
