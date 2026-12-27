x = "%s" % (a, b)
#   ^^^^^^^^^^^^^ percent-format-positional-count-mismatch
#           ^ undefined-variable
#              ^ undefined-variable
y = "%s %s" % (a,)
#   ^^^^^^^^^^^^^^ percent-format-positional-count-mismatch
#              ^ undefined-variable
