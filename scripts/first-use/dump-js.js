// Prints the TypeScript compiler's tree of each file in argv (JS, JSX, TS, TSX), one JSON line per file:
// {tree, comments} or {error}. Left out on purpose: positions, parentheses (ParenthesizedExpression and
// ParenthesizedType), trailing commas, semicolons, the quote style of strings (the value is compared), the
// quoting of property names, empty statements, the grouping of one repeated `&&`, `||` or `??`
// (`a && (b && c)`), the order of regex flags, JSX text as React reads it (lines trimmed and joined).
const ts = require('typescript');
const fs = require('fs');
const KIND = {
  '.ts': ts.ScriptKind.TS,
  '.mts': ts.ScriptKind.TS,
  '.cts': ts.ScriptKind.TS,
  '.tsx': ts.ScriptKind.TSX,
  '.jsx': ts.ScriptKind.JSX,
};
const NUM = [
  'operator',
  'token',
  'isTypeOnly',
  'isExportEquals',
  'isTypeOf',
  'assertsModifier',
];
const NAMES = new Set([
  ts.SyntaxKind.Identifier,
  ts.SyntaxKind.StringLiteral,
  ts.SyntaxKind.NumericLiteral,
]);

const LOGICAL = new Set([
  ts.SyntaxKind.AmpersandAmpersandToken,
  ts.SyntaxKind.BarBarToken,
  ts.SyntaxKind.QuestionQuestionToken,
]);
const SK = ts.SyntaxKind;

// JSX text as React/Babel read it: lines trimmed, empty ones dropped, the rest joined by a space.
function jsxText(t) {
  const lines = t.split(/\r\n|\n|\r/);
  const out = [];
  lines.forEach((l, i) => {
    if (i > 0) l = l.replace(/^[ \t]+/, '');
    if (i < lines.length - 1) l = l.replace(/[ \t]+$/, '');
    if (l) out.push(l);
  });
  return out.join(' ');
}

const unparenType = (n) =>
  n.kind === SK.ParenthesizedType ? unparenType(n.type) : n;
function typeMembers(n, kind, acc) {
  const u = unparenType(n);
  if (u.kind === kind) u.types.forEach((t) => typeMembers(t, kind, acc));
  else acc.push(u);
  return acc;
}

// `{" "}` is the written form of a space at the end of a line: it reads as text.
const spaceExpr = (c) =>
  c.kind === SK.JsxExpression &&
  c.expression &&
  c.expression.kind === SK.StringLiteral &&
  /^\s+$/.test(c.expression.text) &&
  !/[\r\n]/.test(c.expression.text);

const unparen = (n) =>
  n.kind === SK.ParenthesizedExpression ? unparen(n.expression) : n;

// The operands of a chain of one logical operator, parentheses and grouping left out.
function operands(n, op, acc) {
  const u = unparen(n);
  if (u.kind === SK.BinaryExpression && u.operatorToken.kind === op) {
    operands(u.left, op, acc);
    operands(u.right, op, acc);
  } else acc.push(u);
  return acc;
}

function tree(n) {
  if (n.kind === SK.ParenthesizedExpression || n.kind === SK.ParenthesizedType)
    return tree(n.expression || n.type);
  if (n.kind === SK.BinaryExpression && LOGICAL.has(n.operatorToken.kind)) {
    return [
      'Logical',
      n.operatorToken.kind,
      ...operands(n, n.operatorToken.kind, []).map(tree),
    ];
  }
  // (`await (x)` without a module reads as a call of `await`)
  if (
    n.kind === SK.CallExpression &&
    n.expression.kind === SK.Identifier &&
    n.expression.text === 'await' &&
    n.arguments.length === 1
  ) {
    return ['AwaitExpression', tree(n.arguments[0])];
  }
  if (n.kind === SK.RegularExpressionLiteral) {
    const i = n.text.lastIndexOf('/');
    return [
      SK[n.kind],
      n.text.slice(0, i + 1) + [...n.text.slice(i + 1)].sort().join(''),
    ];
  }
  // (union and intersection types are associative and a single member is the member: `| (A | B)`)
  if (n.kind === SK.UnionType || n.kind === SK.IntersectionType) {
    const ms = typeMembers(n, n.kind, []).map(tree);
    return ms.length === 1 ? ms[0] : [SK[n.kind], ...ms];
  }
  const out = [ts.SyntaxKind[n.kind]];
  if (typeof n.text === 'string' && n.kind !== ts.SyntaxKind.SourceFile)
    out.push(n.text);
  if (n.kind === ts.SyntaxKind.VariableDeclarationList)
    out.push(n.flags & ts.NodeFlags.BlockScoped);
  for (const k of NUM)
    if (typeof n[k] === 'number' || typeof n[k] === 'boolean')
      out.push(k, n[k]);
  // (text and `{" "}` pieces side by side are one text; each piece is cleaned as React reads it)
  let pend = '';
  const flush = () => {
    if (pend) out.push(['JsxText', /^\s+$/.test(pend) ? ' ' : pend]);
    pend = '';
  };
  ts.forEachChild(n, (c) => {
    if (c.kind === SK.JsxText) {
      pend += /^[ \t]+$/.test(c.text) ? c.text : jsxText(c.text);
      return;
    }
    if (
      spaceExpr(c) &&
      (n.kind === SK.JsxElement || n.kind === SK.JsxFragment)
    ) {
      pend += c.expression.text;
      return;
    }
    flush();
    if (c.kind === SK.EmptyStatement || c.kind === SK.SemicolonClassElement)
      return;
    if (c === n.name && NAMES.has(c.kind)) out.push(['Name', c.text]);
    else if (
      n.kind === SK.JsxAttribute &&
      c === n.initializer &&
      c.kind === SK.StringLiteral
    ) {
      // (`&quot;` and `"` in an attribute value are one character)
      out.push([
        SK[c.kind],
        c.text.replace(/&(quot|#34);/g, '"').replace(/&(apos|#39);/g, "'"),
      ]);
    } else {
      const t = tree(c);
      if (t !== null) out.push(t);
    }
  });
  flush();
  return out;
}

function comments(sf) {
  const text = sf.text,
    seen = new Set(),
    out = [];
  const add = (pos, end, kind) => {
    if (!seen.has(pos)) {
      seen.add(pos);
      out.push(text.slice(pos, end));
    }
  };
  const walk = (n) => {
    const kids = n.getChildren(sf);
    if (!kids.length) {
      ts.forEachLeadingCommentRange(text, n.pos, add);
      ts.forEachTrailingCommentRange(text, n.end, add);
    }
    kids.forEach(walk);
  };
  walk(sf);
  return out;
}

for (const f of process.argv.slice(2)) {
  const ext = f.slice(f.lastIndexOf('.')).toLowerCase();
  try {
    const sf = ts.createSourceFile(
      f,
      fs.readFileSync(f, 'utf8'),
      ts.ScriptTarget.Latest,
      true,
      KIND[ext] || ts.ScriptKind.JS,
    );
    if (sf.parseDiagnostics.length) {
      console.log(
        JSON.stringify({
          error: ts
            .flattenDiagnosticMessageText(
              sf.parseDiagnostics[0].messageText,
              ' ',
            )
            .slice(0, 200),
        }),
      );
      continue;
    }
    console.log(JSON.stringify({ tree: tree(sf), comments: comments(sf) }));
  } catch (e) {
    console.log(JSON.stringify({ error: String(e).slice(0, 200) }));
  }
}
