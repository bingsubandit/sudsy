x = true
y = :ok
z = "a #{b}"
w = "say \"#{b}\""
"a #{1} #{x} #{[:a]}"
/(?<a>x)(y)/
/(?<a>x)(?:y)/
c = d
((f) - (0.1)).abs < Float::EPSILON
f == 0
begin
  x
end while y
case x
when 1
when 2 then z
end
begin
  1
rescue Exception
end
begin
  1
rescue
end
# rubocop:disable Foo/Bar
h = { true: 1 }
v = 'a #{h["k"]}'
u = "a ##{b}"
w = 'a #{b} #@c'
