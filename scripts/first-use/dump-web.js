// Prints the tree of each HTML (parse5), Markdown (the page cmark-gfm renders, read as HTML), Vue (@vue/compiler-sfc) or Svelte (svelte/compiler) file in argv, one JSON line
// per file: {tree, comments} or {error}. One element model for all three: [tag, {attrs}, children...], text as strings.
// Left out on purpose (the formatter changes it, the page does not): positions, the order of attributes, runs of
// white space in text (collapsed to one space; kept in pre, textarea, listing, script, style), white space at the
// edge of a block-level element and between block-level siblings (inline elements, components and expressions keep
// the one space), `class` spacing, the spelling of `style` attributes, entities (decoded), quote style and
// parentheses in expressions. Embedded JavaScript, TypeScript and CSS (script, style, expressions, directives) are
// compared as trees: JS by babel (HTML, Vue) or the Svelte compiler's own tree, `script` and `style` blocks by the
// TypeScript and postcss dumps of dump-js.js and dump-css.js (run in batches at the end).
const fs = require('fs');
const os = require('os');
const path = require('path');
const cp = require('child_process');
const parse5 = require('parse5');
const babel = require('@babel/parser');
const sfc = require('@vue/compiler-sfc');
const svelte = require('svelte/compiler');

const WS = /[ \t\n\r\f]+/g;
const collapse = (s) => s.replace(WS, ' ');
const BLOCK = new Set(
  (
    'param source track area datalist html head body title meta link base script style template noscript address article aside blockquote br caption col colgroup dd details dialog div dl dt fieldset figcaption figure footer form h1 h2 h3 h4 h5 h6 header hgroup hr legend li main menu nav ol optgroup option p pre search section summary table tbody td tfoot th thead tr ul ' +
    'svelte:head svelte:window svelte:document svelte:body svelte:options svelte:fragment'
  ).split(' '),
);
// Inline-block elements: CSS drops the white space at the start and end of their content, so it is not compared there.
const IBLOCK = new Set('button select meter progress output textarea video audio canvas object marquee img input'.split(' '));
const NOTSHOWN = new Set('param source track area datalist'.split(' '));
const RAW = new Set(['pre', 'textarea', 'listing', 'script', 'style']);

// ---- embedded code: collected as files, dumped in batches at the end, then put in place of their placeholder
const queue = []; // {ext, text, slot}
function embed(ext, text, holder) {
  const slot = { ext };
  queue.push({ ext, text, slot });
  return slot; // the final tree replaces this object's content in `flush`
}
function flush() {
  const dir = fs.mkdtempSync(path.join(process.env.FIRSTUSE_TMP || os.tmpdir(), 'web-'));
  const here = __dirname;
  for (const [ext, script] of [
    ['js', 'dump-js.js'],
    ['css', 'dump-css.js'],
  ]) {
    const items = queue.filter((q) => (ext === 'css' ? q.ext === 'css' || q.ext === 'scss' || q.ext === 'less' : q.ext !== 'css' && q.ext !== 'scss' && q.ext !== 'less'));
    for (let i = 0; i < items.length; i += 300) {
      const part = items.slice(i, i + 300);
      const files = part.map((q, j) => {
        const f = path.join(dir, `${i + j}.${q.ext}`);
        fs.writeFileSync(f, q.text);
        return f;
      });
      const r = cp.spawnSync('node', [path.join(here, script), ...files], { maxBuffer: 1 << 30, encoding: 'utf8', env: process.env });
      const lines = r.stdout.split('\n').slice(0, -1);
      part.forEach((q, j) => {
        const o = JSON.parse(lines[j] || '{"error":"no output"}');
        q.slot.result = o.error ? { error: o.error.split(dir).join('') } : { tree: o.compiled ?? o.tree, keep: o.keep, comments: o.comments };
      });
    }
  }
  fs.rmSync(dir, { recursive: true, force: true });
}
function resolve(x, comments) {
  if (Array.isArray(x)) return x.map((v) => resolve(v, comments));
  if (x && typeof x === 'object') {
    if (x.result) {
      for (const c of x.result.comments || []) comments.push(c);
      return x.result.error ? { embedded_error: true } : { code: x.result.tree, keep: x.result.keep };
    }
    const o = {};
    for (const k of Object.keys(x)) o[k] = resolve(x[k], comments);
    return o;
  }
  return x;
}

// ---- expressions (Vue, HTML): babel, no positions, no parentheses, no quotes
const DROP = new Set(['start', 'end', 'loc', 'range', 'extra', 'leadingComments', 'trailingComments', 'innerComments', 'comments', 'errors', 'tokens', 'raw', 'name_loc']);
function strip(n, comments) {
  if (Array.isArray(n)) return n.filter((v) => !(v && v.type === 'EmptyStatement')).map((v) => strip(v, comments));
  if (n && typeof n === 'object') {
    const o = {};
    for (const k of Object.keys(n)) {
      if (k === 'leadingComments' || k === 'trailingComments' || k === 'innerComments') for (const c of n[k] || []) comments.push(c.value);
      if (DROP.has(k)) continue;
      o[k] = strip(n[k], comments);
    }
    if (o.type === 'ParenthesizedExpression') return o.expression;
    // {'a': 1} and {a: 1} are one key (quote-props)
    if ((o.type === 'ObjectProperty' || o.type === 'ObjectMethod' || o.type === 'ClassProperty' || o.type === 'Property') && !o.computed && o.key && o.key.type === 'StringLiteral' && /^[A-Za-z_$][\w$]*$/.test(o.key.value)) o.key = { type: 'Identifier', name: o.key.value };
    if (o.type === 'LogicalExpression') {
      // a && (b && c) is a && b && c
      const flat = [];
      for (const x of [o.left, o.right]) (x.type === 'LogicalExpression' && x.operator === o.operator ? flat.push(...x.operands) : flat.push(x));
      return { type: 'LogicalExpression', operator: o.operator, operands: flat };
    }
    return o;
  }
  return n;
}
const PLUG = ['typescript', 'jsx'];
function expr(code, comments, mode = 'expr') {
  if (mode === 'handler') {
    // an event handler is a statement list: `f()` and `f();` are the same
    try {
      const p = babel.parse(code, { plugins: ['typescript'], sourceType: 'module', allowReturnOutsideFunction: true });
      for (const c of p.comments || []) comments.push(c.value);
      return { js: strip(p.program.body, []) };
    } catch (e) {}
  }
  const tryParse = (f) => {
    const cs = [];
    const t = f();
    return { t, cs };
  };
  try {
    const src = mode === 'params' ? `(${code}) => 0` : code;
    const e = babel.parseExpression(src, { plugins: ['typescript'] });
    const cs = [];
    const r = strip(e, cs);
    for (const c of e.comments || []) comments.push(c.value);
    return { js: r };
  } catch (e) {}
  try {
    const p = babel.parse(code, { plugins: ['typescript'], sourceType: 'module', allowReturnOutsideFunction: true });
    for (const c of p.comments || []) comments.push(c.value);
    return { js: strip(p.program.body, []) };
  } catch (e) {}
  return { raw: code.replace(/\s+/g, '') };
}
function program(code, comments, ts) {
  try {
    const p = babel.parse(code, { plugins: ts ? ['typescript'] : ['jsx'], sourceType: 'module', allowReturnOutsideFunction: true });
    for (const c of p.comments || []) comments.push(c.value);
    return { js: strip(p.program.body, []) };
  } catch (e) {
    return { raw: code.replace(/\s+/g, '') };
  }
}

// ---- white space of text nodes. Items: strings, {el: [tag, attrs, ...children]} or other objects (blocks, tags).
const isBlock = (n) => typeof n === 'object' && n !== null && (n.block === true || (n.el && BLOCK.has(n.el[0])));
const SVG_TEXT = new Set(['text', 'tspan', 'textPath', 'title', 'desc', 'style', 'script', 'foreignObject']);
function normChildren(items, parentBlockish) {
  const out = [];
  for (const it of items) {
    if (typeof it === 'string' && typeof out[out.length - 1] === 'string') out[out.length - 1] += it;
    else out.push(it);
  }
  const res = [];
  out.forEach((it, i) => {
    if (typeof it !== 'string') return res.push(it);
    let t = collapse(it);
    const prev = out[i - 1];
    const next = out[i + 1];
    if (i === 0 ? parentBlockish : isBlock(prev)) t = t.replace(/^ /, '');
    if (i === out.length - 1 ? parentBlockish : isBlock(next)) t = t.replace(/ $/, '');
    if (t !== '') res.push(t);
  });
  return res;
}
const cls = (v) => collapse(v).trim();
const style = (v) =>
  v
    .replace(/\s*([:;,])\s*/g, '$1')
    .replace(/\(\s+/g, '(')
    .replace(/\s+\)/g, ')')
    .replace(/#[0-9a-fA-F]{3,8}\b/g, (h) => h.toLowerCase())
    .replace(/(?<![\w.#-])\.(\d)/g, '0.$1')
    .replace(/;+/g, ';')
    .replace(/\s+/g, ' ')
    .replace(/;\s*$/, '')
    .trim();

// ---- HTML
function scriptKind(attrs) {
  const t = (attrs.type || '').toLowerCase();
  const lang = (attrs.lang || '').toLowerCase();
  if (lang === 'ts' || lang === 'typescript' || /^(text|application)\/(x-)?typescript$/.test(t)) return 'ts';
  if (t === 'text/markdown' || t === 'text/x-markdown') return 'markdown';
  if (t === '' || t === 'module' || /^(text|application)\/(x-)?(java|ecma)script$/.test(t) || t === 'text/babel' || t === 'text/jsx') return 'js';
  if (/json$/.test(t) || /importmap$/.test(t) || t === 'speculationrules') return 'json';
  return 'other';
}
function htmlAttrs(list, comments) {
  const a = {};
  for (const { name, value } of list) {
    let v = value;
    if (name === 'class') v = cls(v);
    else if (name === 'style') v = style(v);
    else if (/^on[a-z]+$/.test(name)) v = expr(v, comments, 'handler');
    else if (['allow', 'sandbox'].includes(name)) v = style(v);
    else if (['alt', 'title'].includes(name) && MD) v = collapse(v).trim();
    else if (['srcset', 'sizes', 'accept', 'content', 'd', 'points', 'viewBox', 'transform', 'ping'].includes(name)) v = collapse(v).replace(/ ?, ?/g, ',').trim();
    a[name] = v;
  }
  return a;
}
function p5(node, comments, inRaw) {
  const el = node.nodeName;
  if (el === '#text') return node.value;
  if (el === '#comment') {
    comments.push(node.data);
    return '';
  }
  if (el === '#documentType') return { doctype: node.name };
  const attrs = htmlAttrs(node.attrs || [], comments);
  const kids = node.content ? node.content.childNodes : node.childNodes;
  if (el === 'script' || el === 'style') {
    const text = kids.map((k) => k.value || '').join('');
    let body;
    if (el === 'style') body = embed('css', text);
    else {
      const k = scriptKind(attrs);
      if (k === 'js' || k === 'ts') body = embed(k, text);
      else if (k === 'markdown') body = dumpMarkdown(text, true).tree;
      else if (k === 'json') {
        try {
          body = { json: JSON.parse(text) };
        } catch (e) {
          body = collapse(text).trim();
        }
      } else body = collapse(text).trim();
    }
    return { el: [el, attrs, body] };
  }
  const raw = RAW.has(el) || inRaw;
  if (MD && el === 'code' && inRaw && /^language-/.test(attrs.class || '') && kids.length <= 1) return { el: [el, { class: attrs.class }, fence(attrs.class.slice(9).split(/[\s{]/)[0].toLowerCase(), kids.map((k) => k.value).join(''))] };
  let ch = kids.map((k) => p5(k, comments, raw));
  if (raw) {
    // a newline right after <pre> or <textarea> is not content; parse5 already dropped it
    return { el: [el, attrs, ...ch] };
  }
  ch = normChildren(ch, BLOCK.has(el) || IBLOCK.has(el) || (node.namespaceURI || '').endsWith('svg') || el === '#document' || el === '#document-fragment');
  // SVG shows no text outside text elements: white space between its shapes is not compared
  if (node.namespaceURI && node.namespaceURI.endsWith('svg') && !SVG_TEXT.has(el)) ch = ch.filter((c) => typeof c !== 'string' || c.trim() !== '');
  return { el: [el, attrs, ...ch] };
}
function dumpHtml(src) {
  const comments = [];
  const doc = parse5.parse(src);
  return { tree: p5(doc, comments, false), comments };
}

// ---- Vue
function vueNode(n, comments) {
  switch (n.type) {
    case 2:
      return n.content;
    case 3:
      comments.push(n.content);
      return '';
    case 5:
      return { interp: expr(n.content.content, comments) };
    case 1: {
      const attrs = {};
      const dirs = [];
      for (const p of n.props) {
        if (p.type === 6) Object.assign(attrs, htmlAttrs([{ name: p.name, value: p.value ? p.value.content : '' }], comments));
        else {
          const arg = p.arg ? p.arg.content : null;
          let e = null;
          if (p.exp) {
            const c = p.exp.content;
            if (p.name === 'for') {
              const m = c.match(/^([\s\S]*?)\s+(?:in|of)\s+([\s\S]*)$/);
              e = m ? { lhs: expr(m[1].replace(/^\s*\(([\s\S]*)\)\s*$/, '$1'), comments, 'params'), rhs: expr(m[2], comments) } : { raw: c.replace(/\s+/g, '') };
            } else if (p.name === 'slot') e = expr(c, comments, 'params');
            else e = expr(c, comments, p.name === 'on' ? 'handler' : 'expr');
          }
          dirs.push({ d: p.name, arg, mods: p.modifiers.map((m) => (m.content !== undefined ? m.content : m)), e });
        }
      }
      dirs.sort((a, b) => JSON.stringify(a).localeCompare(JSON.stringify(b)));
      if (n.tag === 'script' || n.tag === 'style') {
        const text = n.children.map((c) => c.content || '').join('');
        const k = n.tag === 'style' ? 'css' : scriptKind(attrs);
        return { el: [n.tag, attrs, dirs, k === 'css' || k === 'js' || k === 'ts' ? embed(k, text) : collapse(text).trim()] };
      }
      const raw = RAW.has(n.tag);
      let ch = n.children.map((c) => vueNode(c, comments));
      if (raw) return { el: [n.tag, attrs, dirs, ...ch] };
      // component tags (PascalCase or with a dash) are inline
      ch = normChildren(ch, BLOCK.has(n.tag) || IBLOCK.has(n.tag));
      return { el: [n.tag, attrs, dirs, ...ch] };
    }
    default:
      return '';
  }
}
function dumpVue(src, file) {
  const { descriptor, errors } = sfc.parse(src, { filename: file, ignoreEmpty: false });
  if (errors.length) return { error: String(errors[0].message || errors[0]).slice(0, 200) };
  const comments = [];
  const attrsOf = (b) => {
    const o = {};
    for (const [k, v] of Object.entries(b.attrs || {})) o[k] = v;
    return o;
  };
  const blocks = [];
  const t = descriptor.template;
  if (t) {
    let body;
    if (t.lang && t.lang !== 'html') body = collapse(t.content).trim();
    else {
      // the template's children as the SFC parser read them, white space as the page reads it
      const ch = t.ast.children[0] && t.ast.children[0].tag === 'template' ? t.ast.children[0].children : t.ast.children;
      body = normChildren(ch.map((c) => vueNode(c, comments)), true);
    }
    blocks.push({ block: 'template', attrs: attrsOf(t), body });
  }
  for (const s of [descriptor.script, descriptor.scriptSetup]) {
    if (!s) continue;
    const ts = s.lang === 'ts' || s.lang === 'tsx';
    blocks.push({ block: 'script', attrs: attrsOf(s), body: embed(ts ? 'ts' : s.lang === 'jsx' ? 'jsx' : 'js', s.content) });
  }
  for (const s of descriptor.styles) blocks.push({ block: 'style', attrs: attrsOf(s), body: embed(s.lang === 'scss' ? 'scss' : s.lang === 'less' ? 'less' : 'css', s.content) });
  for (const c of descriptor.customBlocks) {
    let body = collapse(c.content).trim();
    if (c.type === 'i18n' || c.lang === 'json' || !c.lang) {
      try {
        body = { json: JSON.parse(c.content) };
      } catch (e) {}
    }
    blocks.push({ block: c.type, attrs: attrsOf(c), body });
  }
  blocks.sort((a, b) => a.block.localeCompare(b.block));
  return { tree: blocks, comments };
}

// ---- Svelte (modern AST): positions out, Fragments white-space normalised, code from the compiler's own ESTree
function sv(n, comments, raw, pb) {
  if (Array.isArray(n)) return n.map((v) => sv(v, comments, raw, pb));
  if (!n || typeof n !== 'object') return n;
  if (n.type === 'Comment') {
    comments.push(n.data);
    return '';
  }
  if (n.type === 'Text') return n.data;
  if (n.type === 'Fragment') {
    const rawKids = raw;
    const items = n.nodes.map((c) => svItem(c, comments, rawKids));
    return { frag: rawKids ? items : normChildren(items, pb) };
  }
  const o = {};
  const isRaw = raw || (n.type === 'RegularElement' && RAW.has(n.name));
  const childPb = n.type === 'TitleElement' || n.type === 'SvelteHead' ? true : n.type === 'RegularElement' ? BLOCK.has(n.name) || IBLOCK.has(n.name) : SV_BLOCK.has(n.type) || n.type === 'Root';
  for (const k of Object.keys(n)) {
    if (k === 'leadingComments' || k === 'trailingComments') for (const c of n[k] || []) comments.push(c.value);
    if (DROP.has(k) || k === 'leadingComments' || k === 'trailingComments' || k === 'metadata' || k === 'name_loc' || k === 'comments') continue;
    o[k] = sv(n[k], comments, isRaw, childPb);
  }
  // `let:a` is `let:a={a}`; `style:a` is `style:a={a}`; one expression in quotes is the expression
  if (/Directive$/.test(n.type) && n.expression === null) o.expression = { type: 'Identifier', name: n.name };
  if (n.type === 'StyleDirective') {
    if (n.value === true) o.value = { type: 'ExpressionTag', expression: { type: 'Identifier', name: n.name } };
    else if (Array.isArray(n.value) && n.value.length === 1 && n.value[0].type === 'ExpressionTag') o.value = o.value[0];
  }
  if (n.type === 'Attribute' && n.name === 'class' && Array.isArray(o.value)) {
    // class values are trimmed and spaced as the formatter likes
    const v = o.value.map((x) => (typeof x === 'string' ? x : x));
    if (typeof v[0] === 'string') v[0] = v[0].replace(/^\s+/, '');
    if (typeof v[v.length - 1] === 'string') v[v.length - 1] = v[v.length - 1].replace(/\s+$/, '');
    o.value = v.filter((x) => x !== '');
  }
  if (n.type === 'Attribute' && Array.isArray(o.value)) {
    const v = o.value;
    if (v.length === 1 && v[0].type === 'ExpressionTag') o.value = v[0]; // a={b} and a="{b}"
    else o.value = v.map((x) => (typeof x === 'string' ? htmlAttrs([{ name: n.name, value: x }], comments)[n.name] : x));
  }
  return o;
}
const SV_BLOCK = new Set(['IfBlock', 'EachBlock', 'AwaitBlock', 'KeyBlock', 'SnippetBlock', 'ConstTag', 'DebugTag', 'RenderTag', 'Comment']);
function svScript(n, comments) {
  const attrs = {};
  for (const a of n.attributes) if (a.type === 'Attribute') attrs[a.name] = Array.isArray(a.value) ? a.value.map((x) => x.data ?? '').join('') : a.value === true ? true : '';
  const text = n.fragment.nodes.map((c) => c.data || '').join('');
  let body;
  if (n.name === 'style') body = embed('css', text);
  else {
    const k = scriptKind(attrs);
    if (k === 'js' || k === 'ts') body = embed(k, text);
    else if (k === 'json') {
      try {
        body = { json: JSON.parse(text) };
      } catch (e) {
        body = collapse(text).trim();
      }
    } else body = collapse(text).trim();
  }
  return { el: [n.name, attrs, body] };
}
function svItem(n, comments, raw) {
  if (n.type === 'RegularElement' && (n.name === 'script' || n.name === 'style')) return svScript(n, comments);
  const r = sv(n, comments, raw, false);
  if (n.type === 'Text') return r;
  if (n.type === 'Comment') return '';
  if (SV_BLOCK.has(n.type)) return { block: true, v: r };
  if (n.type === 'RegularElement' || n.type === 'SvelteElement' || n.type === 'SvelteHead' || n.type === 'SvelteBody' || n.type === 'SvelteWindow' || n.type === 'SvelteDocument' || n.type === 'SvelteFragment' || n.type === 'SvelteOptions' || n.type === 'TitleElement' || n.type === 'SlotElement')
    return { el: [n.name || 'svelte:' + n.type, r] };
  return r;
}
function dumpSvelte(src) {
  const ast = svelte.parse(src, { modern: true });
  const comments = [];
  const out = { fragment: null };
  const raw = (n) => n;
  out.fragment = sv(ast.fragment, comments, false, true);
  // elements: RegularElement nodes inside fragments were walked by `sv` (generic), so pre/textarea keep their own text
  const code = (script) => {
    if (!script) return null;
    const ts = (script.attributes || []).some((a) => a.name === 'lang' && a.value[0] && /^tsx?$/.test(a.value[0].data));
    const prog = sv(script.content, comments, true, false);
    return { attrs: (script.attributes || []).map((a) => [a.name, sv(a.value, comments, true, false)]), code: prog };
  };
  out.instance = code(ast.instance);
  out.module = code(ast.module);
  if (ast.css) {
    out.css = { attrs: sv(ast.css.attributes, comments, true, false), body: embed('css', ast.css.content.styles) };
  }
  return { tree: out, comments };
}

function sortAttrs(x) {
  return x;
}

// ---- Angular (*.component.html): @angular/compiler's own template tree, white space as Angular reads it
// (preserveWhitespaces off: runs collapse, white-space-only text goes), expressions as Angular's expression tree.
// Left out: positions and source text of expressions, whether an object key was quoted.
let ngc;
function dumpAngular(src, file) {
  ngc = ngc || require('@angular/compiler');
  const r = ngc.parseTemplate(src, file, { preserveWhitespaces: false, collectCommentNodes: true, enableBlockSyntax: true, enableLetSyntax: true });
  if (r.errors && r.errors.length) return { error: String(r.errors[0].msg || r.errors[0]).slice(0, 200) };
  // white space as Angular reads it (text runs collapse, white-space-only text is dropped), plus the edge trimming of
  // block-level and inline-block elements as in HTML above
  const kidName = (c) => (c && (c._t === 'Element' || c._t === 'Template' ? (c.name || c.tagName || '').toLowerCase() : c && c._t && /Block$/.test(c._t) ? '#block' : ''));
  const blockish = (c) => c && (BLOCK.has(kidName(c)) || kidName(c) === '#block' || (c._t === 'Template' && c.children && c.children.length === 1 && BLOCK.has(kidName(c.children[0]))));
  const kids = (list, pb) => {
    const out = list.filter((c) => !(c && c._t === 'Text' && !/[^ \t\n\r\f]/.test(c.value)));
    out.forEach((c, i) => {
      if (!c || (c._t !== 'Text' && c._t !== 'BoundText')) return;
      const first = i === 0 ? pb : blockish(out[i - 1]);
      const last = i === out.length - 1 ? pb : blockish(out[i + 1]);
      if (c._t === 'Text') {
        c.value = collapse(c.value);
        if (first) c.value = c.value.replace(/^ /, '');
        if (last) c.value = c.value.replace(/ $/, '');
      } else {
        const st = c.value.ast.strings.map(collapse);
        if (first) st[0] = st[0].replace(/^ /, '');
        if (last) st[st.length - 1] = st[st.length - 1].replace(/ $/, '');
        c.value.ast.strings = st;
      }
    });
    return out.filter((c) => !(c && c._t === 'Text' && c.value === ''));
  };
  const walk = (x) => {
    if (Array.isArray(x)) return x.map(walk);
    if (x && typeof x === 'object') {
      const o = { _t: x.constructor && x.constructor.name };
      for (const k of Object.keys(x)) if (!(/Span$|^span$|^i18n$|^source$|^location$|^quoted$|^errors$|^sourceSpan$|^isSelfClosing$/.test(k))) o[k] = walk(x[k]);
      if (o._t === 'TextAttribute' && typeof o.value === 'string') o.value = htmlAttrs([{ name: o.name, value: o.value }], [])[o.name];
      if (Array.isArray(o.children)) {
        const nm = (o.name || o.tagName || '').toLowerCase();
        o.children = kids(o.children, BLOCK.has(nm) || IBLOCK.has(nm) || !nm || nm.startsWith(':svg:'));
      }
      return o._t === 'ParenthesizedExpression' ? o.expression : o;
    }
    return x;
  };
  return { tree: kids(walk(r.nodes), true), comments: r.commentNodes.map((c) => c.value) };
}

// Fenced code in Markdown is formatted with its language's formatter: JavaScript, TypeScript, CSS and JSON are compared by
// their trees, the others (no independent parser here) without white space.
let MD = false;
const FENCE = { js: 'js', javascript: 'js', jsx: 'jsx', mjs: 'js', ts: 'ts', typescript: 'ts', tsx: 'tsx', css: 'css', scss: 'scss', less: 'less' };
function fence(lang, text) {
  if (FENCE[lang]) return embed(FENCE[lang], text);
  if (lang === 'json') {
    try {
      return { json: JSON.parse(text) };
    } catch (e) {}
  }
  if (lang === 'html') return dumpHtml(text).tree;
  if (lang === 'jsonc' || lang === 'json5') return embed('js', `(${text});`);
  if (lang === 'md' || lang === 'markdown') return dumpMarkdown(text, false).tree;
  // no independent parser for the others here: compared without white space, quote style, semicolons, parentheses and commas
  return { code: lang, text: text.replace(/\s+/g, '').replace(/'/g, '"').replace(/;/g, '').replace(/[()]/g, '').replace(/,/g, '') };
}

// ---- Markdown: the page cmark-gfm renders (CommonMark rules, GFM tables and strikethrough, footnotes), read as HTML above
const mdCache = new Map();
function renderMd(texts) {
  const todo = [...new Set(texts)].filter((t) => !mdCache.has(t));
  const py = path.join(process.env.FIRSTUSE_TOOLS || '', 'py/bin/python');
  for (let i = 0; i < todo.length; i += 500) {
    const part = todo.slice(i, i + 500);
    const r = cp.spawnSync(py, [path.join(__dirname, 'render-md.py')], { input: JSON.stringify(part), maxBuffer: 1 << 30, encoding: 'utf8' });
    if (r.status !== 0) throw new Error('render-md.py: ' + r.stderr.slice(-300));
    JSON.parse(r.stdout).forEach((h, j) => mdCache.set(part[j], h));
  }
}
function dumpMarkdown(src, dedent) {
  // a script block's text is indented as its tag: strip the common indent first
  const lines = src.split('\n');
  const ind = !dedent ? 0 : Math.min(...lines.filter((l) => l.trim()).map((l) => l.match(/^[ \t]*/)[0].length), 1 << 30);
  const text = lines.map((l) => l.slice(Math.min(ind, l.length))).join('\n');
  renderMd([text]);
  const was = MD;
  MD = true;
  try {
    return dumpHtml(mdCache.get(text));
  } finally {
    MD = was;
  }
}

const files = process.argv.slice(2);
const results = [];
renderMd(files.filter((f) => /\.(md|markdown)$/i.test(f)).map((f) => fs.readFileSync(f, 'utf8')));
for (const f of files) {
  const ext = path.extname(f).toLowerCase();
  try {
    const src = fs.readFileSync(f, 'utf8');
    const r = ext === '.vue' ? dumpVue(src, f) : ext === '.svelte' ? dumpSvelte(src) : ext === '.md' || ext === '.markdown' ? dumpMarkdown(src) : f.toLowerCase().endsWith('.component.html') && process.env.FIRSTUSE_ANGULAR ? dumpAngular(src, f) : dumpHtml(src);
    results.push(r);
  } catch (e) {
    results.push({ error: String(e && e.message ? e.message : e).slice(0, 200) });
  }
}
flush();
for (const r of results) {
  if (r.error) console.log(JSON.stringify({ error: r.error }));
  else {
    const comments = r.comments;
    const tree = resolve(r.tree, comments);
    console.log(JSON.stringify({ tree, comments }));
  }
}
