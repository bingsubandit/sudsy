def nested(a, b, c):
    if a:
        if b:
            return 1
        else:
            return 2
    if c:
        return 3


def loop_break(y):
    while True:
        match y:
            case 1:
                break
    g()
