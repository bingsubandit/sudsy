# Prints the RubyVM syntax tree of each file given (ARGV), positions left out, one JSON line per file:
# {"tree": ..., "comments": [...]} or {"error": ...}. Comments come from Ripper.
require "json"
require "ripper"
# Normalised on purpose: `__LINE__` (its value moves when the formatter adds or removes a line), and the pieces
# of an interpolated string (re-indenting a squiggly heredoc splits its text at other places; the text is the same).
def norm(n)
  case n
  when RubyVM::AbstractSyntaxTree::Node
    return [:LINE] if n.type == :LINE

    kids = n.children.map { |c| norm(c) }
    return kids_join(n.type, kids) if %i[DSTR DXSTR DREGX].include?(n.type)

    [n.type, *kids]
  when Array then n.map { |c| norm(c) }
  when Symbol, String, Integer, Float, nil, true, false then n
  else n.to_s
  end
end

def kids_join(type, kids)
  out = [kids[0].to_s.dup]
  kids[1..].compact.flat_map { |k| k.is_a?(Array) && k[0] == :LIST ? k[1..].compact : [k] }.each do |k|
    if k.is_a?(Array) && k[0] == :STR
      out.last.is_a?(String) ? out.last << k[1].to_s : out << k[1].to_s.dup
    else
      out << k
    end
  end
  type == :DSTR && out.size == 1 ? [:STR, out[0]] : [type, *out]
end
ARGV.each do |f|
  src = File.read(f).scrub
  begin
    tree = norm(RubyVM::AbstractSyntaxTree.parse(src))
    comments = Ripper.lex(src).select { |t| t[1] == :on_comment || t[1] == :on_embdoc }.map { |t| t[2] }
    puts JSON.generate({ tree: tree, comments: comments })
  rescue SyntaxError, StandardError => e
    puts JSON.generate({ error: e.message[0, 200] })
  end
end
