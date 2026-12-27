def a(x, y)
  z = 1
# ^ unused-local-variable
  _w = y
# ^^ underscore-prefixed-variable-used
  puts _w
  x
end
[1].each { |i| i }
[1].each { |i| 1 }
#           ^ unused-block-argument
def b(*)
  [1].map { |_v| 1 }
end
def c(p)
#     ^ unused-method-argument
  1
end
def d(&blk)
  yield
end
x, _y = [1, 2]
puts x
puts "#{x}"
if (z ||= 1)
end
_x = 1
^^ underscore-prefixed-variable-used
[1].each { |x| puts _x }
#           ^ unused-block-argument
def e(x, _z)
#     ^ unused-method-argument
#        ^^ underscore-prefixed-variable-used
  _z
end
def g(q)
#     ^ unused-method-argument
  eval("q")
end
def h(a, size: 1, kw:); a; end
#        ^^^^ unused-method-argument
#                 ^^ unused-method-argument
l = ->(k:, o: 1) { 1 }
^ unused-local-variable
#      ^ unused-block-argument
#          ^ unused-block-argument
[1].each { |a, k:| a }
#              ^ unused-block-argument
i = 0
^ unused-local-variable
[1, 2].each { |i| i = 5 }
#              ^ unused-block-argument
def n(u); binding; end
def n2(u); local_variables; end
#      ^ unused-method-argument
