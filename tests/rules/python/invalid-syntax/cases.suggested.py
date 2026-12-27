def sync_function(items):
    async for item in items: pass
    async with items: pass


async def async_function(items):
    async for item in items: pass
    async with items: pass


def generic[T](x): pass
class Box[U, *U]: pass
__debug__ = 1
first, __debug__ = 1, 2
