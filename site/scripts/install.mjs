// The install channels, written once: the install tabs of the landing page and of Getting started
// (src/components/InstallTabs.astro) and the Markdown twin of Getting started (agents.mjs) read them.
// The smoke test checks each command against the README's install table.
// The line to give an AI agent: the "AI agent" install tab and the README row say it.
export const setupUrl = 'https://bingsubandit.github.io/sudsy/setup.md';
export const agentPrompt = `Set up Sudsy in this repo: follow ${setupUrl}`;

const releases = 'https://github.com/bingsubandit/sudsy/releases';

export const channels = [
  {
    label: 'npm',
    command: 'npm i -D @sudsylint/sudsy',
    note: 'Run it with <code>npx sudsy</code>.',
    text: 'Run it with `npx sudsy`.',
  },
  {
    label: 'PyPI',
    command: 'pip install sudsy',
    note: 'Or run it without installing: <code>uvx sudsy</code>.',
    text: 'Or run it without installing: `uvx sudsy`.',
  },
  { label: 'Homebrew', command: 'brew install bingsubandit/sudsy/sudsy' },
  {
    label: 'Scoop',
    command:
      'scoop bucket add sudsy https://github.com/bingsubandit/scoop-sudsy; scoop install sudsy',
  },
  {
    label: 'Binary',
    note: `Download the archive for your platform (Linux, macOS or Windows, x64 or arm64) from the <a href="${releases}">GitHub releases</a> and put <code>sudsy</code> on your <code>PATH</code>.`,
    text: `Download the archive for your platform (Linux, macOS or Windows, x64 or arm64) from the [GitHub releases](${releases}) and put \`sudsy\` on your \`PATH\`.`,
  },
  {
    label: 'AI agent',
    agent: true,
    command: agentPrompt,
    lang: 'text',
    note: 'Paste it into your coding agent.',
    text: 'Paste it into your coding agent.',
  },
];

// The Markdown form, for the twin of Getting started.
export const installMarkdown = () =>
  channels
    .map((c) =>
      [
        `**${c.label}**`,
        c.command && '```' + (c.lang ?? 'sh') + '\n' + c.command + '\n```',
        c.text,
      ]
        .filter(Boolean)
        .join('\n\n'),
    )
    .concat(nextStep.text)
    .join('\n\n');

// The step after installing, shown under every install tab, on Getting started, in its Markdown twin and in the
// README (the smoke test compares the README line with `nextStep.text`). The npm tab's note names `npx sudsy`.
const code = (t) => t.replace(/`([^`]*)`/g, '<code>$1</code>');
const nextText =
  'Next, run `sudsy init`: it asks about languages, keeps the style of your current tools and can set up AI agents. Then run `sudsy check` (`sudsy format` to fix).';
export const nextStep = { text: nextText, html: code(nextText) };
