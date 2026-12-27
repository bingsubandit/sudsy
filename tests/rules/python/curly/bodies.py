x = a if b else c
#   ^ undefined-variable
#        ^ undefined-variable
#               ^ undefined-variable
if a:
#  ^ undefined-variable
    b()
#   ^ undefined-variable
while a:
#     ^ undefined-variable
    b()
#   ^ undefined-variable
