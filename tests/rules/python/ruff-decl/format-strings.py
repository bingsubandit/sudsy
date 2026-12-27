y = {}
x = "%-5s|" % 5
#   ^^^^^^^^^^^ printf-string-formatting
x = "%.3s" % 3.14159
#   ^^^^^^^^^^^^^^^^ printf-string-formatting
x = "%5s" % None
#   ^^^^^^^^^^^^ printf-string-formatting
x = "%.f" % 1.5
#   ^^^^^^^^^^^ printf-string-formatting
x = "%d" % 3.7
#   ^^^^^^^^^^ printf-string-formatting
x = "{[k]}".format(y)
#   ^^^^^^^^^^^^^^^^^ f-string
x = "{y[k]}".format(y=y)
#   ^^^^^^^^^^^^^^^^^^^^ f-string
x = y if y else"{}".format(y)
#              ^^^^^^^^^^^^^^ f-string
x = "{}".format(a for a in y)
#   ^^^^^^^^^^^^^^^^^^^^^^^^^ f-string
x = "{0} {1} {0}".format(y, 2)
#   ^^^^^^^^^^^^^^^^^^^^^^^^^^ f-string
x = "{1} {0}".format(y, y)
#   ^^^^^^^^^^^^^^^^^^^^^^ f-string
x = "{} {1}".format(y, y)
#   ^^^^^^^^^^^^^^^^^^^^^ string-dot-format-mixing-automatic
x = "{[01]}".format(y)
#   ^^^^^^^^^^^^^^^^^^ f-string
x = "{0.real}".format(1)
#   ^^^^^^^^^^^^^^^^^^^^ f-string
x = "a" "%s" % y
#   ^^^^^^^^^^^^ printf-string-formatting
x = "a" "{}".format(y)
#   ^^^^^^^^^^^^^^^^^^ f-string
