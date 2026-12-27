x = 0
if x:
^ if-with-same-arms
    x = 1
elif x:
    x = 1
if x:
    x = 2
elif x:
    # a comment: the branches are not joined
    x = 2
