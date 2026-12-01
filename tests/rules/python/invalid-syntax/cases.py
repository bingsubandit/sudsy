def sync_function(items):
    async for item in items: pass
#   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ invalid-syntax
    async with items: pass
#   ^^^^^^^^^^^^^^^^^^^^^^ invalid-syntax


async def async_function(items):
    async for item in items: pass
    async with items: pass


def generic[T, T](x): pass
#              ^ duplicate-type-parameter
class Box[U, *U]: pass
#             ^ duplicate-type-parameter
__debug__ = 1
^^^^^^^^^ invalid-syntax
first, __debug__ = 1, 2
#      ^^^^^^^^^ invalid-syntax
