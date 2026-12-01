// The guide "Set up with an AI agent" (/setup.md): a decision guide for `sudsy init`. Its tool, config-file, preset and
// flag lists are read from what init uses: the config-file constants and the `Tool` enum and `InitArgs` of
// crates/cli/src/init/ (parsed as text), and the presets of docs/ai/parity/site.json. `checkFlags` fails the build
// when the page names a flag the CLI lacks.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { base, siteData } from '../config.mjs';
import { agentPrompt, channels } from './install.mjs';

const dir = resolve(process.cwd(), '../crates/cli/src/init/');
const src = (f) => readFileSync(`${dir}/${f}`, 'utf8');
const kebab = (s) => s.replace(/(?<!^)([A-Z])/g, '-$1').toLowerCase();

// `pub const NAME: [&str; N] = [...]` of a module: its config file names.
function consts(file) {
  const out = {};
  for (const m of src(file).matchAll(
    /pub const (\w+): \[&str; \d+\] =\s*\[([^\]]*)\];/g,
  ))
    out[m[1]] = [...m[2].matchAll(/"([^"]+)"/g)].map((x) => x[1]);
  return out;
}

// The `--from` values (the `Tool` enum), in order.
export const fromTools = () =>
  [
    ...src('mod.rs')
      .match(/enum Tool \{([^}]*)\}/)[1]
      .matchAll(/^\s+([A-Z]\w+),/gm),
  ].map((m) => kebab(m[1]));

// The long flags of `sudsy init` (the fields of `InitArgs`).
export function initFlags() {
  const body = src('mod.rs').match(/pub struct InitArgs \{([\s\S]*?)\n\}/)[1];
  const flags = [];
  let attr = '';
  for (const line of body.split('\n')) {
    const a = line.match(/#\[arg\((.*)\)\]/);
    if (a) attr = a[1];
    const f = line.match(/^\s+(\w+): /);
    if (f) {
      flags.push(
        '--' + (attr.match(/long = "([^"]+)"/)?.[1] ?? f[1].replace(/_/g, '-')),
      );
      attr = '';
    }
  }
  return flags;
}

// Where each `--from` tool's config lives: the init module, its constants (`files` readable as they are, `js` only by
// running the tool with `--run-tools`) and what the tool sets.
const SOURCES = {
  yamllint: ['yamllint.rs', ['FILES'], [], 'lint'],
  prettier: ['prettier.rs', ['FILES'], ['JS_CONFIGS'], 'style'],
  biome: ['biome.rs', ['FILES'], [], 'style and lint'],
  eslint: ['eslint.rs', ['FILES'], ['JS_CONFIGS'], 'lint'],
  stylecop: ['stylecop.rs', ['FILES'], [], 'lint (C# style rules)'],
  stylelint: ['stylelint.rs', ['FILES'], ['JS_CONFIGS'], 'lint'],
  csharpier: ['csharpier.rs', ['FILES'], [], 'style'],
  ruff: ['ruff.rs', ['FILES'], [], 'style and lint', ['pyproject.toml']],
  black: ['black.rs', [], [], 'style', ['pyproject.toml']],
  'html-validate': ['html.rs', ['HTML_VALIDATE_FILES'], [], 'lint'],
  htmlhint: ['html.rs', ['HTMLHINT_FILES'], [], 'lint'],
  'html-eslint': ['eslint.rs', ['FILES'], [], 'lint'],
};

export function tools() {
  const names = fromTools();
  const missing = names.filter((n) => !SOURCES[n]);
  if (missing.length || names.length !== Object.keys(SOURCES).length)
    throw new Error(
      `site/scripts/setup.mjs: SOURCES and the Tool enum of crates/cli/src/init/mod.rs differ (${missing})`,
    );
  return names.map((name) => {
    const [file, files, js, sets, extra = []] = SOURCES[name];
    const c = consts(file);
    const list = (keys) => keys.flatMap((k) => c[k] ?? []);
    return { name, files: [...list(files), ...extra], js: list(js), sets };
  });
}

// Presets by language, from the support table (a preset of a shared language, such as Vue's, once).
export function presets() {
  const seen = new Set();
  const by = new Map();
  for (const l of siteData().languages)
    for (const p of l.presets) {
      if (seen.has(p)) continue;
      seen.add(p);
      const lang = p.split('/')[0];
      by.set(lang, [...(by.get(lang) ?? []), p.slice(lang.length + 1)]);
    }
  return by;
}

const list = (a) => a.map((f) => `\`${f}\``).join(', ');

export function setupPage() {
  const t = tools();
  const toolRows = t.map(
    (x) =>
      `| \`${x.name}\` | ${list(x.files)}${x.js.length ? `; JavaScript: ${list(x.js)}` : ''} | ${x.sets} |`,
  );
  const presetRows = [...presets()].map(
    ([lang, names]) =>
      `| ${lang} | ${names.map((n) => `\`${lang}/${n}\``).join(', ')} |`,
  );
  const jsTools = t.filter((x) => x.js.length).map((x) => x.name);
  const cmd = (label) => channels.find((c) => c.label === label).command;
  return `An AI agent can set up Sudsy in a repository by itself. Give it this line:

\`\`\`text
${agentPrompt}
\`\`\`

The agent installs Sudsy, looks at what the repository already uses, and runs \`sudsy init --yes\` once with the flags below. \`--yes\` only means that nothing waits for a prompt: every question of \`sudsy init\` gets the answer the repository shows. Flags are listed in \`sudsy init --help\`.

## 1. Install Sudsy

Use the way the repository installs its tools:

- \`package.json\` exists: \`${cmd('npm')}\`, then run it with \`npx sudsy\` (write \`npx sudsy\` for \`sudsy\` below).
- Python project (\`pyproject.toml\`, \`requirements*.txt\`): \`${cmd('PyPI')}\`, or \`uvx sudsy\` without installing.
- Otherwise \`${cmd('Homebrew')}\`, \`${cmd('Scoop')}\` or the binary from the [GitHub releases](https://github.com/bingsubandit/sudsy/releases) on the \`PATH\`.

## 2. Answer the questions of \`sudsy init\`

| Question | What to look at in the repository | Flag |
|---|---|---|
| Languages | Nothing: init scans the files. | none |
| Style | A formatter config from the table below. Several: one flag each. None: Sudsy's defaults. \`.editorconfig\` is read by Sudsy as it is. | \`--from <tool>\` |
| Lint | A linter config from the table below, \`--from <tool>\` for each. No config of its own, but CI or the scripts of \`package.json\` run a linter: the preset of the languages from the preset table. Neither: Sudsy's defaults. | \`--from <tool>\` or \`--preset <language>/<tool>\` |
| JavaScript configs | The config is JavaScript (the files marked JavaScript below) and the tool is in \`node_modules/.bin\`. Init runs that tool to read the config. | \`--run-tools\` |
| AI agents | Always: the skill, the MCP server and the Claude Code hooks. | \`--agents\` |
| Editor | A \`.vscode/\` folder. | \`--vscode\` |
| CI | \`.github/workflows\` has a lint or format step. | \`--ci\` |

### Tool configs for \`--from\`

| \`--from\` | Config files | Sets |
|---|---|---|
${toolRows.join('\n')}

JavaScript configs of ${list(jsTools)} are read only with \`--run-tools\`; without it init says so and skips them. \`.editorconfig\` needs no flag. No \`--from\` exists for other tools: use the preset of the language.

### Presets for \`--preset\`

Each is \`<language>/<name>\`; repeat the flag for several languages. The full list with what each sets is in [Presets](${base}/reference/presets/).

| Language | Presets |
|---|---|
${presetRows.join('\n')}

## 3. Run init once

Put the flags together. For a repository with a Prettier config, an ESLint flat config, \`.vscode/\` and a CI lint step:

\`\`\`sh
sudsy init --yes --from prettier --from eslint --run-tools --agents --vscode --ci
\`\`\`

Init refuses to replace an existing \`sudsy.yaml\` (\`--force\` replaces it).

## 4. After init

1. Run \`sudsy check\`.
2. Report the findings by language and rule, and every line init printed that says \`not migrated\`.
3. Ask the user before running \`sudsy format\` on the whole repository: it rewrites files.
4. Ask the user before removing the old tools' configs or their CI steps.
`;
}

// Every `--flag` on the page must be a flag of `sudsy init` (help included).
export function checkFlags(text) {
  const known = new Set([...initFlags(), '--help']);
  const bad = [...text.matchAll(/(?<![\w-])(--[a-z][a-z-]*)/g)]
    .map((m) => m[1])
    .filter((f) => !known.has(f));
  if (bad.length)
    throw new Error(`the setup page names flags \`sudsy init\` lacks: ${bad}`);
}
