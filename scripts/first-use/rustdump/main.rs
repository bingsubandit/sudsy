// Prints syn's tree of each file in argv, one JSON line per file: {"tree": [lines], "comments": [...]} or
// {"error": ...}. The tree is syn's pretty Debug output without the lines of the Comma tokens, and a pair
// `Comma` lines left out: a trailing comma may change. The `use` items (one line per imported path) and the
// `mod x;` declarations of each module come last, sorted: the formatter orders and merges them, which changes
// no meaning (a `#[macro_use]` module stays in the tree, its place matters). Comments come from rustc's lexer.
use quote::ToTokens;
use ra_ap_rustc_lexer::{tokenize, FrontmatterAllowed, TokenKind};
use syn::visit_mut::{self, VisitMut};
use proc_macro2::Literal;
use syn::punctuated::Punctuated;
use syn::{Arm, Attribute, Block, Expr, ExprLit, Item, Lit, LitStr, Macro, Meta, Stmt, Token, UseTree};

fn leaves(t: &UseTree, prefix: &str, out: &mut Vec<String>) {
    match t {
        UseTree::Path(p) => leaves(&p.tree, &format!("{prefix}{}::", p.ident), out),
        UseTree::Name(n) => out.push(format!("{prefix}{}", n.ident)),
        UseTree::Rename(r) => out.push(format!("{prefix}{} as {}", r.ident, r.rename)),
        UseTree::Glob(_) => out.push(format!("{prefix}*")),
        UseTree::Group(g) => g.items.iter().for_each(|t| leaves(t, prefix, out)),
    }
}

/// What the formatter changes on purpose: the comma after a match arm, a block around the one expression (or
/// macro call) of an arm or a closure, the `;` after a `return`, `break` or `continue` (the block diverges either way), the
/// blanks at the end of a doc line.
struct Norm;

/// `{ e }` is `e` as the body of an arm or a closure.
fn unbrace(body: &mut Box<Expr>) {
    if let Expr::Block(b) = &**body {
        if let (None, true, [one]) = (&b.label, b.attrs.is_empty(), &b.block.stmts[..]) {
            match one {
                Stmt::Expr(e, None) => *body = Box::new(e.clone()),
                Stmt::Macro(m) if m.semi_token.is_none() => {
                    *body = Box::new(Expr::Macro(syn::ExprMacro { attrs: m.attrs.clone(), mac: m.mac.clone() }));
                }
                _ => {}
            }
        }
    }
}

impl VisitMut for Norm {
    fn visit_arm_mut(&mut self, a: &mut Arm) {
        visit_mut::visit_arm_mut(self, a);
        a.comma = None;
        unbrace(&mut a.body);
    }

    fn visit_expr_closure_mut(&mut self, c: &mut syn::ExprClosure) {
        visit_mut::visit_expr_closure_mut(self, c);
        unbrace(&mut c.body);
    }

    // The arguments of a macro that read as a list of expressions are compared as such (the formatter lays them out).
    fn visit_macro_mut(&mut self, m: &mut Macro) {
        if let Ok(args) = m.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            let mut args: Vec<Expr> = args.into_iter().collect();
            args.iter_mut().for_each(|e| self.visit_expr_mut(e));
            m.tokens = Literal::string(&lines(&format!("{args:#?}")).join("\n")).into_token_stream();
        }
    }

    // The `use` items of a block are sorted and merged like those of a module.
    fn visit_block_mut(&mut self, b: &mut Block) {
        visit_mut::visit_block_mut(self, b);
        let mut items: Vec<Item> = Vec::new();
        let mut rest = Vec::new();
        for s in b.stmts.drain(..) {
            match s {
                Stmt::Item(i @ Item::Use(_)) => items.push(i),
                s => rest.push(s),
            }
        }
        if !items.is_empty() {
            let mut moved = Vec::new();
            pull(&mut items, "", &mut moved);
            moved.sort();
            rest.insert(0, Stmt::Item(Item::Verbatim(Literal::string(&moved.join("\n")).into_token_stream())));
        }
        b.stmts = rest;
    }

    fn visit_stmt_mut(&mut self, s: &mut Stmt) {
        visit_mut::visit_stmt_mut(self, s);
        if let Stmt::Expr(Expr::Return(_) | Expr::Break(_) | Expr::Continue(_), semi) = s {
            *semi = None;
        }
    }

    // (`Option::<T>` in a type is `Option<T>`)
    fn visit_type_path_mut(&mut self, t: &mut syn::TypePath) {
        for seg in &mut t.path.segments {
            if let syn::PathArguments::AngleBracketed(a) = &mut seg.arguments {
                a.colon2_token = None;
            }
        }
        visit_mut::visit_type_path_mut(self, t);
    }

    fn visit_variadic_mut(&mut self, v: &mut syn::Variadic) {
        v.comma = None;
        visit_mut::visit_variadic_mut(self, v);
    }

    fn visit_attribute_mut(&mut self, a: &mut Attribute) {
        visit_mut::visit_attribute_mut(self, a);
        if let Meta::NameValue(nv) = &mut a.meta {
            if let (true, Expr::Lit(ExprLit { lit: Lit::Str(s), .. })) = (nv.path.is_ident("doc"), &nv.value) {
                let t = LitStr::new(s.value().trim_end(), s.span());
                nv.value = Expr::Lit(ExprLit { attrs: Vec::new(), lit: Lit::Str(t) });
            }
        }
    }
}

/// The lines of a Debug dump without the ones that may change: commas, token spacing, a trailing comma in a list.
fn lines(dump: &str) -> Vec<String> {
    let v: Vec<String> = dump
        .lines()
        .filter(|l| l.trim() != "Comma," && !l.trim().starts_with("spacing: "))
        .map(|l| l.replace(" ,)", ")").replace(" ,]", "]"))
        .collect();
    // (a `,` token before the end of a token stream: `Punct {`, `char: ',',`, `},`, then the `],` that ends it)
    let at = |i: usize, t: &str| v.get(i).is_some_and(|l| l.trim() == t);
    let mut out = Vec::with_capacity(v.len());
    let mut i = 0;
    while i < v.len() {
        if at(i, "Punct {") && at(i + 1, "char: ',',") && at(i + 2, "},") && at(i + 3, "],") {
            i += 3;
        } else {
            out.push(v[i].clone());
            i += 1;
        }
    }
    out
}

fn text(x: &impl ToTokens) -> String {
    x.to_token_stream().to_string().replace(" ,)", ")").replace(" ,]", "]")
}

/// Moves the `use` items and `mod x;` declarations out of `items` into `out`, one line each.
fn pull(items: &mut Vec<Item>, at: &str, out: &mut Vec<String>) {
    let mut keep = Vec::new();
    for mut it in items.drain(..) {
        match &mut it {
            Item::Use(u) => {
                let head = format!("{at}{} {} use ", u.attrs.iter().map(text).collect::<Vec<_>>().join(" "), text(&u.vis));
                let lead = if u.leading_colon.is_some() { "::" } else { "" };
                let mut ls = Vec::new();
                leaves(&u.tree, lead, &mut ls);
                out.extend(ls.into_iter().map(|l| format!("{head}{l}")));
            }
            Item::Mod(m) if m.content.is_none() && !m.attrs.iter().any(|a| text(a).contains("macro_use")) => {
                out.push(format!("{at}{} {} mod {}", m.attrs.iter().map(text).collect::<Vec<_>>().join(" "), text(&m.vis), m.ident));
            }
            Item::Mod(m) => {
                if let Some((_, c)) = &mut m.content {
                    pull(c, &format!("{at}{}::", m.ident), out);
                }
                keep.push(it);
            }
            _ => keep.push(it),
        }
    }
    *items = keep;
}

fn json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                o.push('\\');
                o.push(c)
            }
            c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o + "\""
}

fn main() {
    for f in std::env::args().skip(1) {
        let src = std::fs::read_to_string(&f).unwrap_or_default();
        match syn::parse_file(&src) {
            Err(e) => println!("{{\"error\":{}}}", json(&e.to_string())),
            Ok(mut file) => {
                Norm.visit_file_mut(&mut file);
                let mut moved = Vec::new();
                pull(&mut file.items, "", &mut moved);
                moved.sort();
                let tree: Vec<String> = lines(&format!("{file:#?}"))
                    .into_iter()
                    .chain(moved)
                    .map(|l| json(&l))
                    .collect();
                let (mut comments, mut at) = (Vec::new(), 0);
                for t in tokenize(&src, FrontmatterAllowed::No) {
                    if matches!(t.kind, TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }) {
                        comments.push(json(&src[at..at + t.len as usize]));
                    }
                    at += t.len as usize;
                }
                println!("{{\"tree\":[{}],\"comments\":[{}]}}", tree.join(","), comments.join(","));
            }
        }
    }
}
