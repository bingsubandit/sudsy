from os import id


class A:
    min = 1

    def f(self, max):
        type = 2
#       ^^^^ redefines-builtin-id
        return type
