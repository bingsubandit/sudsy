import os
#      ^^ unused-import
import sys, re
#           ^^ unused-import
from m import (
    a,
    b,
#   ^ unused-import
)
from n import c; import json
#             ^ unused-import
#                       ^^^^ unused-import


def f():
    import glob
#          ^^^^ unused-import


print(sys, a)
if f:
    import abc
#          ^^^ unused-import
