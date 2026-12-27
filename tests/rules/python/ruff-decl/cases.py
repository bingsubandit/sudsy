def f():
    a, b = g()
#      ^ unused-unpacked-variable
#          ^ undefined-variable
    return a

class A:
    x = []
#       ^^ mutable-class-default

import os as os
^^^^^^^^^^^^^^^ unsorted-imports
#      ^^^^^^^^ useless-import-alias

def f(a):
#   ^ redeclared-variable
    with g() as a:
#        ^ undefined-variable
#               ^ shadowed-variable
        pass

x = ["a" "b", "c"]
#    ^^^^^^^ implicit-concat-in-collection

__all__ = ["b", "a"]
#         ^^^^^^^^^^ unsorted-dunder-all

class A:
#     ^ redeclared-variable
    __slots__ = ("b", "a")
#               ^^^^^^^^^^ unsorted-dunder-slots

import sys
^ unsorted-imports
import os
#      ^^ redeclared-variable

import functools
class A:
#     ^ redeclared-variable
    @functools.cache
#   ^^^^^^^^^^^^^^^^ cached-method
    def f(self):
        pass

def f(x=list()):
#   ^ redeclared-variable
#       ^^^^^^ function-call-in-default
#       ^^^^^^ mutable-argument-default
    pass

import subprocess
^^^^^^^^^^^^^^^^^ unsorted-imports
subprocess.run(["ls"])
^^^^^^^^^^^^^^^^^^^^^^ subprocess-run-without-check

a = b = "x"
x = ", ".join([a, b])
#   ^^^^^^^^^^^^^^^^^ static-join

x = "%s" % y
#   ^^^^^^^^ printf-string-formatting
#          ^ undefined-variable

x = "{}".format(y)
#   ^^^^^^^^^^^^^^ f-string
#               ^ undefined-variable

import re
^^^^^^^^^ unsorted-imports
x = re.compile("a", re.I)
#                   ^^^^ regex-flag-alias

x = "%s: %5.2f %-4d%% {" % (y, y, 3)
#   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ printf-string-formatting
#                           ^ undefined-variable
#                              ^ undefined-variable
x = "%*d" % (y, y)
#   ^^^^^^^^^^^^^^ printf-string-formatting
#            ^ undefined-variable
#               ^ undefined-variable
x = "{} {name}".format(y, name=y)
#   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ f-string
#                      ^ undefined-variable
#                              ^ undefined-variable
x = "{!r:>5} {{}}".format(y.z)
#   ^^^^^^^^^^^^^^^^^^^^^^^^^^ f-string
#                         ^ undefined-variable
x = "{:>5}".format(y["k"])
#                  ^ undefined-variable
x = "{}".format(y if y else 0)
#   ^^^^^^^^^^^^^^^^^^^^^^^^^^ f-string
#               ^ undefined-variable
#                    ^ undefined-variable

import os as os
#      ^^^^^^^^ useless-import-alias
#            ^^ redeclared-variable
