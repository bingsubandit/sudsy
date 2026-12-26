if a == a
  b
end
h = { a: 2 }
case x
when 1 then y
when 1 then z
end
if a && (b = c)
  d
end
begin
  run
rescue
end
x = 1
# not part of the clause
begin
  run
rescue
  # ignored on purpose
end
begin
  run
rescue # trails the keyword
end
def f
  run
  # before the clause
rescue NameError
end
