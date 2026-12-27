def a(x, y)
  z = 1
  _w = y
  puts _w
  x
end
[1].each { |i| i }
[1].each { |_i| 1 }
def b(*)
  [1].map { |_v| 1 }
end
def c(_p)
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
[1].each { |x| puts _x }
def e(x, _z)
  _z
end
def g(q)
  eval("q")
end
def h(a, size: 1, kw:); a; end
l = ->(k:, o: 1) { 1 }
[1].each { |a, k:| a }
i = 0
[1, 2].each { |i| i = 5 }
def n(u); binding; end
def n2(u); local_variables; end
