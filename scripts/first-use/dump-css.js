// Prints the postcss tree of each CSS, SCSS or Less file in argv, one JSON line per file: {tree, comments,
// compiled} or {error}. `compiled` is the compressed output of sass (CSS, SCSS) or lessc (Less) when the file
// compiles on its own (trees.py then compares that and not the tree). Left out of the tree: positions, raws,
// the quote style of strings, whitespace (collapsed and removed around , : ( ) > ~ and the like), the spelling of numbers (.50 is 0.5).
const fs = require('fs');
const path = require('path');
const postcss = require('postcss');
const syntaxes = {
  '.scss': require('postcss-scss'),
  '.less': require('postcss-less'),
};
const sass = require('sass');
const less = require('less');

const num = (s) =>
  s.replace(
    /(?<![\w.#$@-])([+-]?)(\d+\.(?!\.)\d*|\.\d+|\d+)(?:e([+-]?\d+))?/gi,
    (m, sign, d, e) =>
      sign +
      String(Number(d)) +
      (e && parseInt(e, 10) ? 'e' + parseInt(e, 10) : ''),
  );
const quotes = (s) =>
  s.replace(/"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'/g, (m) =>
    m[0] === '"'
      ? m
      : '"' +
        m
          .slice(1, -1)
          .replace(/\\(.)|"/g, (x, c) =>
            x === '"' ? '\\"' : c === "'" ? "'" : x,
          ) +
        '"',
  );
// `[a=b]` is `[a="b"]` and blanks inside the brackets and around the operator and `|` do not count.
const attr = (s) =>
  s.replace(/\[([^\]]*)\]/g, (m, inner) => {
    const t = inner
      .trim()
      .replace(/\s*([~|^$*]?=)\s*/, '$1')
      .replace(/^([^=|]*?)\s*\|\s*/, '$1|');
    return '[' + t.replace(/^([^=]+=)([^"'\s][^\s]*)/, '$1"$2"') + ']';
  });
// What the formatter may change on purpose and CSS reads the same: the case of everything but strings and names
// that code reads by their case (kept apart in `keep`), blanks around punctuation, operators and combinators,
// comments (compared apart), a trailing comma in a list, the spelling of numbers and quotes.
const KEEP = /(?<!\d)(?:[.#$@%][a-zA-Z_]|--)[\w-]*/g;
function sp(s, keep) {
  s = s.replace(/\/\*[\s\S]*?\*\//g, '');
  const parts = attr(quotes(s)).split(/("(?:[^"\\]|\\.)*")/);
  const t = parts
    .map((x, i) =>
      i % 2
        ? x
        : (i > 0 ? x.trimStart() : x)
            .replace(/\s+/g, ' ')
            .replace(/ ?([,:()>~+*/;{}]) ?/g, '$1')
            .replace(/(\d)\.(?=\.\.\.)/g, '$1')
            .replace(/ ?\.\.\./g, '...')
            .replace(/,\)/g, ')')
            .replace(/(^|[(,:]|[a-z]\()- /g, '$1-')
            .replace(/(@[\w@-]+(?:\[[^\]]*\])*) \[/g, '$1[')
            .replace(/(@[\w@-]+(?:\[[^\]]*\])+) \[/g, '$1[')
            .toLowerCase(),
    )
    .map((x, i, a) => (i % 2 === 0 && i < a.length - 1 ? x.trimEnd() : x))
    .join('');
  if (keep)
    for (const m of s.matchAll(KEEP))
      if (!/^#[0-9a-f]{3,8}$/i.test(m[0])) keep.push(m[0]);
  return num(t.trim()).replace(/,$/, '');
}

// The comments of a source, found by a scan (postcss-scss drops some): `/* */` and, in SCSS and Less, `//`.
function scan(src, line) {
  const out = [];
  for (let i = 0; i < src.length;) {
    const c = src[i];
    if (c === '/' && src[i + 1] === '*') {
      const e = src.indexOf('*/', i + 2);
      out.push(src.slice(i, e < 0 ? src.length : e + 2));
      i = e < 0 ? src.length : e + 2;
    } else if (line && c === '/' && src[i + 1] === '/') {
      const e = src.slice(i).search(/\r|\n|$/);
      out.push(src.slice(i, i + e).trimEnd());
      i += e;
    } else if (c === '"' || c === "'") {
      let j = i + 1;
      while (j < src.length && src[j] !== c && src[j] !== '\n')
        j += src[j] === '\\' ? 2 : 1;
      i = j + 1;
    } else if (
      /^url\(/i.test(src.slice(i, i + 4)) &&
      !/^url\(\s*["']/i.test(src.slice(i, i + 12))
    ) {
      const e = src.indexOf(')', i);
      i = e < 0 ? src.length : e + 1;
    } else i++;
  }
  return out;
}

function walk(n, keep) {
  const out = [n.type];
  if (n.type === 'comment') {
    return null;
  }
  if (n.type === 'rule') out.push(sp(n.selector, keep));
  if (n.type === 'decl')
    out.push(sp(n.prop, keep), sp(n.value, keep), !!n.important);
  // (a Less variable `@a : 1` and `@a: 1` differ in where the colon is)
  if (n.type === 'atrule') {
    // (`@page:first` has the name `page:first` for postcss, `@include a() // c` holds the comment)
    const m = /^(\w[\w-]*)(:.*)?$/.exec(n.name) || [0, n.name, ''];
    let params =
      (m[2] || '') + ((n.raws.params && n.raws.params.raw) || n.params || '');
    params = params.replace(/(^|\s)\/\/.*$/, '');
    out.push(m[1].toLowerCase(), sp(params, keep).replace(/^:/, ''));
  }
  for (const c of n.nodes || []) {
    const w = walk(c, keep);
    if (w) out.push(w);
  }
  return out;
}

(async () => {
  for (const f of process.argv.slice(2)) {
    const ext = path.extname(f).toLowerCase();
    try {
      const src = fs.readFileSync(f, 'utf8');
      const root = postcss()
        .process(src, { from: f, syntax: syntaxes[ext] })
        .sync().root;
      const keep = [];
      const res = {
        tree: walk(root, keep),
        keep,
        comments: scan(src, ext !== '.css'),
        compiled: null,
      };
      try {
        if (ext === '.css') throw 0; // (plain CSS passes through sass: its tree decides)
        if (ext === '.less')
          res.compiled = sp(
            (await less.render(src, { filename: f, compress: true })).css,
            (res.ckeep = []),
          );
        else
          res.compiled = sp(
            sass.compile(f, {
              style: 'compressed',
              logger: sass.Logger.silent,
              loadPaths: [path.dirname(f)],
            }).css,
            (res.ckeep = []),
          );
      } catch (e) {}
      console.log(JSON.stringify(res));
    } catch (e) {
      console.log(JSON.stringify({ error: String(e).slice(0, 200) }));
    }
  }
})();
