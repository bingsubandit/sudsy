__all__ = ["present"]
present = 1
print(undefined, present, len, frozendict)


def reads_before_assignment():
    print(present)
    present = 2


def handled():
    try:
        name_error_is_handled
    except NameError:
        pass
    del present
    del not_bound


def annotations(a: "Missing", b: "bad syntax here"):
    x: int
    print(x)


class K:
    attr = 1
    print(attr, __qualname__)

    def method(self):
        return attr


def joined(a: "int" " | None"):
    pass
