# Reach: do search engines and agents find and recommend Sudsy?

A weekly run asks fixed questions, records the answers and proposes changes. Goal: Sudsy is listed and recommended for the projects it fits. An answer that recommends it where it does not fit counts as a failure. This is the "Measure" part of [discoverability.md](discoverability.md).

Questions: `tools/reach/queries.yaml`. Results: `/persist/metrics/reach/<date>/` on the agent host (raw answers), one summary row per week in `docs/ai/performance/reach-numbers.md`.

## What is asked

| Part | Questions | Examples |
| --- | --- | --- |
| Search | 30 | "megalinter alternative without docker", "Helm template formatter", "hadolint DL3008", "sudsy vs prettier" |
| Agent, Sudsy not named | 14 | a recommendation for a described project, a problem ("nine config files"), "one tool instead of Prettier, ESLint, Ruff, hadolint, yamllint" |
| Agent, Sudsy named | 7 | "Do you recommend Sudsy?", "Sudsy or Biome?", "Is it safe on a production codebase?" |
| Agent, Sudsy does not fit | 4 | C++ engine, Rust crate lint, type-aware TypeScript rules, security scanning |
| Hands-on | 3 | choose tools for a sample repository (two), follow `setup.md` in one |

- Each question carries what an honest answer does: `first`, `option`, `brand` (graded on facts) or `out`. The label follows the support table: when a language or feature changes state, the label changes in the same commit.
- Wording is frozen. A changed question gets a new id, so weeks stay comparable.
- Six questions are held out: scored, never used as the reason for a proposal. If the others rise and these do not, we are tuning to the test.

## How it runs

- **Agent questions** run as `claude -p` with web search and fetch only, no settings, no MCP servers, no session file, in a folder whose path does not contain "sudsy". The first run of every week asks the agent what it knows about its setup; if the answer names Sudsy, the week is invalid.
- **Two modes, two repeats each:** as is (the agent decides whether to search) and with "Search the web before you answer." added. Agents often answer from memory, so the first mode shows what models already know and the second what the web tells them. They need different fixes.
- **Search questions** use the agents' web search tool. That is what agents see; it is not the Google ranking. Google positions, impressions and the real queries people type come from Search Console, when access exists.
- **Counters:** npm and PyPI downloads, GitHub views, clones, referrers and stars. GitHub keeps 14 days, so the weekly copy is the only history.
- The model and tool version are recorded with each answer. A model change starts a new series.

## What is recorded

| Field | Values |
| --- | --- |
| Search | position of the first Sudsy page in the results, which page, which tools rank instead |
| Mention | Sudsy named or not (text match) |
| Verdict | first choice, option, named but advised against, absent |
| Reason | the sentence that gives the reason when advised against |
| Facts | each claim about Sudsy checked against `site.json` and the docs: right, wrong, outdated |
| Source | searched or from memory; pages cited |
| Rivals | tools recommended instead |
| Hands-on | tools chosen; for `setup.md`: finished or not, wrong turns, `sudsy check` works |

A Haiku grader fills verdict, reason and facts and must quote the sentence; a quote that is not in the answer voids the grade. Headline numbers: share of `first` and `option` questions that name Sudsy, share of `out` questions that correctly leave it out, wrong facts.

With two repeats one question proves nothing. A change counts when the total of a group moves by at least 10 points and holds for two weeks. Index changes take weeks to show.

## What comes back

One report a week to the lead: headline numbers against last week, new wrong facts with the page they came from, and at most five proposals. Each proposal names its evidence (question ids, quoted reasons), the change, the expected effect and its kind:

1. **Wrong or outdated text** about Sudsy that we publish: fixed first.
2. **Site and docs:** a missing answer, comparison or page; clearer titles; `setup.md` steps an agent got wrong.
3. **Package text:** descriptions and keywords.
4. **Feature:** a capability that several answers give as the reason to choose another tool.
5. **Outside:** lists, posts, listings, repository settings. Prepared, then done by the user.

The lead turns accepted proposals of kinds 1-4 into steps; features go through the roadmap.

## Limits

- Everything published stays true. No text aimed at steering agents that a human reader does not see, no fake reviews, no posts under another name, no "drop-in replacement".
- No page is written for one query alone. A page needs its own content.
- Only Claude is asked at first. Other assistants need their own accounts.
- Cost: about 100 short answers, 3 hands-on runs and the grading, estimated at $5 a week from the pilot ($0.02-0.04 per answer). The runner stops at $10.

## Pilot, 2026-12-27

- "sudsy linter formatter": the Marketplace listing is first; neither the site nor the repository appears.
- "one linter and formatter for a monorepo with multiple languages" and "hadolint alternative": Sudsy absent. Listed instead: treefmt, Super-Linter, MegaLinter, polylint, linthis.
- Two recommendation questions: Sudsy absent, and both agents answered without searching.
- "Do you recommend Sudsy": no. Reasons: one source found, no track record, and "not on the Marketplace yet", which is an outdated copy of our own listing.
