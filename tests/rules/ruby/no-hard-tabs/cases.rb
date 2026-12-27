a = <<~X
	in heredoc
^ no-hard-tabs
X
b = %w[a	b]
#       ^ no-hard-tabs
c = /a	b/
#     ^ no-hard-tabs
d = "x	#{a}"
#     ^ no-hard-tabs
e = 1	+ 2
#    ^ no-hard-tabs
