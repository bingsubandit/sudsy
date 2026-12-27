if True: pass
if 1 == 2: pass
if True: pass
while 1: pass
if (b := f()): pass
d = {"k": 1, "k": 2, **d, **d}
match a:
    case 1: pass
    case 1: pass
    case 2 if d: pass
    case 2 if not d: pass
    case 3 if d: pass
    case 3 if d: pass
try:
    int()
except Exception:
    pass  # ignored on purpose
try:
    int()
except Exception:
    # ignored on purpose
    pass
try:
    int()
except Exception:
    pass
