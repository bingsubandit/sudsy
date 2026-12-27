from typing import overload


@overload
def f(type: int) -> int: ...
@overload
def f(type: str) -> str: ...
def f(id):
#     ^^ redefines-builtin-id
    return id
