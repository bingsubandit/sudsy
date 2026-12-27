// Prints javac's tree of each file in args, positions left out, one JSON line per file:
// {"tree": "...", "comments": [...]} or {"error": ...}. Parentheses are dropped (the formatter may
// add or remove
// them); comments come from javac's scanner. Run: java --add-exports
// jdk.compiler/com.sun.tools.javac.parser=ALL-UNNAMED
// --add-exports jdk.compiler/com.sun.tools.javac.util=ALL-UNNAMED Dump.java FILE...
import com.sun.source.tree.*;
import com.sun.source.util.*;
import java.nio.file.*;
import java.util.*;
import javax.tools.*;

public class Dump {
    static String json(String s) {
        StringBuilder b = new StringBuilder("\"");
        for (char c : s.toCharArray()) {
            if (c == '"' || c == '\\') b.append('\\').append(c);
            else if (c < 32) b.append(String.format("\\u%04x", (int) c));
            else b.append(c);
        }
        return b.append('"').toString();
    }

    static class Dumper extends TreeScanner<Void, StringBuilder> {
        @Override
        public Void scan(Tree t, StringBuilder sb) {
            if (t == null) return null;
            if (t instanceof ParenthesizedTree p) return scan(p.getExpression(), sb);
            if (t instanceof CompilationUnitTree cu) {
                // (the order of the imports is formatting: they are compared as a sorted list)
                sb.append("(COMPILATION_UNIT");
                if (cu.getPackage() != null) scan(cu.getPackage(), sb);
                List<String> imports = new ArrayList<>();
                for (ImportTree i : cu.getImports()) {
                    StringBuilder one = new StringBuilder(i.isStatic() ? "static" : "");
                    scan(i, one);
                    imports.add(one.toString());
                }
                Collections.sort(imports);
                for (String i : imports) sb.append(i);
                for (Tree d : cu.getTypeDecls()) scan(d, sb);
                sb.append(')');
                return null;
            }
            sb.append('(').append(t.getKind());
            if (t instanceof IdentifierTree i) sb.append(' ').append(i.getName());
            else if (t instanceof MemberSelectTree m) sb.append(' ').append(m.getIdentifier());
            else if (t instanceof LiteralTree l) sb.append(' ').append(l.getValue());
            else if (t instanceof VariableTree v) sb.append(' ').append(v.getName());
            else if (t instanceof MethodTree m) sb.append(' ').append(m.getName());
            else if (t instanceof ClassTree c) sb.append(' ').append(c.getSimpleName());
            else if (t instanceof ModifiersTree m) sb.append(' ').append(m.getFlags());
            else if (t instanceof PrimitiveTypeTree p)
                sb.append(' ').append(p.getPrimitiveTypeKind());
            else if (t instanceof TypeParameterTree p) sb.append(' ').append(p.getName());
            else if (t instanceof LabeledStatementTree l) sb.append(' ').append(l.getLabel());
            else if (t instanceof BreakTree b) sb.append(' ').append(b.getLabel());
            else if (t instanceof ContinueTree c) sb.append(' ').append(c.getLabel());
            super.scan(t, sb);
            sb.append(')');
            return null;
        }
    }

    public static void main(String[] args) throws Exception {
        JavaCompiler jc = ToolProvider.getSystemJavaCompiler();
        for (String f : args) {
            String src = Files.readString(Path.of(f));
            try {
                DiagnosticCollector<JavaFileObject> diags = new DiagnosticCollector<>();
                StandardJavaFileManager fm = jc.getStandardFileManager(diags, null, null);
                JavacTask task =
                        (JavacTask)
                                jc.getTask(
                                        null,
                                        fm,
                                        diags,
                                        List.of("-proc:none"),
                                        null,
                                        fm.getJavaFileObjects(Path.of(f)));
                StringBuilder sb = new StringBuilder();
                for (CompilationUnitTree cu : task.parse()) new Dumper().scan(cu, sb);
                String err = null;
                for (Diagnostic<?> d : diags.getDiagnostics())
                    if (d.getKind() == Diagnostic.Kind.ERROR) {
                        err = d.getMessage(null);
                        break;
                    }
                if (err != null) {
                    System.out.println("{\"error\":" + json(err) + "}");
                    continue;
                }
                StringBuilder cs = new StringBuilder();
                for (String c : comments(src))
                    cs.append(cs.length() > 0 ? "," : "").append(json(c));
                System.out.println(
                        "{\"tree\":" + json(sb.toString()) + ",\"comments\":[" + cs + "]}");
            } catch (Throwable e) {
                System.out.println("{\"error\":" + json(String.valueOf(e)) + "}");
            }
        }
    }

    /** The comments of a source, found by a scan that steps over string, char and text-block literals. */
    static List<String> comments(String s) {
        List<String> out = new ArrayList<>();
        int i = 0, n = s.length();
        while (i < n) {
            char c = s.charAt(i);
            if (c == '/' && s.startsWith("//", i)) {
                int e = i;
                while (e < n && s.charAt(e) != '\n' && s.charAt(e) != '\r') e++;
                out.add(s.substring(i, e));
                i = e;
            } else if (c == '/' && s.startsWith("/*", i)) {
                int e = s.indexOf("*/", i + 2);
                e = e < 0 ? n : e + 2;
                out.add(s.substring(i, e));
                i = e;
            } else if (c == '"' && s.startsWith("\"\"\"", i)) {
                int e = i + 3;
                while (e < n && !(s.startsWith("\"\"\"", e) && s.charAt(e - 1) != '\\')) e++;
                i = e + 3;
            } else if (c == '"' || c == '\'') {
                int e = i + 1;
                while (e < n && s.charAt(e) != c && s.charAt(e) != '\n')
                    e += s.charAt(e) == '\\' ? 2 : 1;
                i = e + 1;
            } else i++;
        }
        return out;
    }
}
