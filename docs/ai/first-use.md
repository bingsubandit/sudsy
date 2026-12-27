# First-use sweep

What a new user sees: Sudsy with default options (no `sudsy.yaml`, the languages that are off by default stay off) on 124 public repositories, each cloned shallow at the commit in the table. `corpus` build of `cli` (optimized, with the before/after safety check; a release build skips it) and the C# worker, Linux agent host; times are wall clock seconds of `lint` (`lint --format json`), `format` and `fix` over the whole repository.

## Re-run

`bash scripts/first-use.sh [NAME...]` (every repository, or the named ones; `FIRSTUSE_ALL=1` turns every language on). Run it through `scripts/long.sh --start`. It clones into `$CARGO_TARGET_DIR/firstuse/`, never runs anything of the clone (no scripts, builds, hooks or installs) and deletes each clone after its run. Per repository it writes `NAME.summary.json`, `NAME.samples.json`, `NAME.lint.json` and `evidence/NAME/` (the original of each crashed, unstable, refused or flagged file, and `PATH.format.after` / `PATH.fix.after` of a flagged one). A repository with its own `sudsy.yaml` is skipped. The table and a PROBLEMS list print at the end.

## What a repository goes through

`init --yes` (committed in the clone, so later steps compare with the post-init state), `lint`, `format`, `format` again, `format --check`; then on the pristine tree `fix` (safe fixes) and `fix` again. Measured per repository:

- exit status per step and panics (none in the last run); files refused or skipped, by reason: `crashes` counts the file errors of the format step, `skipped` the files a provider declined (Flow 1,473, template syntax 114, Python 2 57, JSONC with trailing commas 12, zsh 7, non-INI 4);
- `unstable`: files the second `format` still changes; `fix_unstable`: files the second `fix` still changes;
- `parse_bad`: a touched file that an independent parser rejects after the run (the parsers below) or that `sudsy lint` reports as a syntax error;
- `meaning_bad`: after `format`, a touched file whose tree differs from its original by a parser that is not ours: Python `ast` (docstrings stripped; `f"text"` equals `"text"`; `del (a, b)` equals `del a, b`), JSON, YAML, TOML and XML, and the languages of the next section. `fix_trees`: the same after `fix`; a fix changes trees on purpose (unused imports, `is None`), so these are read, not counted as failures;
- `comments_bad`: touched files whose comments (the multiset of their texts, blanks collapsed) differ after `format` or `fix`, every language of the next section; `orig_unparsable`: touched files the independent parser rejects before the run (not compared; counted per language in the summary).

### Independent trees

`scripts/first-use/trees.py BEFORE AFTER OUT.json [LANG...]` compares the tree and the comments of every file before and after, from the parsers in `$FIRSTUSE_TOOLS` (default `$CARGO_TARGET_DIR/tools`; without the folder only the Python, JSON, YAML, TOML and XML checks run). One dump program per language prints positions-free JSON; all files of a run are compared (batches of 400 per process, no cap):

| Language         | Parser (pinned)                                                                                                       | What the dump ignores (the formatter changes it on purpose)                                                                                                                  |
| ---------------- | --------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ruby             | RubyVM AST, ruby 3.4.6                                                                                                | `__LINE__` values, a string split into pieces                                                                                                                                |
| JS, JSX, TS, TSX | TypeScript 5.9.3 compiler API                                                                                         | parentheses, trailing commas, `&&`/`\|\|`/`??` chain nesting, empty statements, regex flag order, JSX text whitespace per React rules, attribute entities, one-member unions |
| CSS, SCSS, Less  | postcss 8.5.35, postcss-scss 4.0.9, postcss-less 9.0.0; SCSS and Less also the compiled output of sass and less 4.9.1 | case outside names, blanks, comments, number and quote spelling, hex case; names read by case (classes, ids, variables, custom properties) are compared exactly              |
| Shell            | shfmt v3.14.1 `--to-json`                                                                                             | positions                                                                                                                                                                    |
| Go               | go1.26.12 go/ast                                                                                                      | positions                                                                                                                                                                    |
| Java             | Temurin 21.0.13 javac tree                                                                                            | positions; the words of a reflowed `//` comment are compared, not its lines                                                                                                  |
| PHP              | PHP-Parser v5.7.0 on PHP 8.4.23                                                                                       | the spelling of strings and arrays, `var $x` is `public $x`, the empty last slot of a list                                                                                   |
| Rust             | syn 2.0.119 (`scripts/first-use/rustdump`)                                                                            | commas of arms and lists, `{ e }` bodies of arms and closures, `use` and `mod x;` order (compared as a sorted list), `Option::<T>` in types, the comma after `...`           |

Known noise of the dump: JSX text that looks like a `//` comment is counted as a comment (one prettier test input).

Not compared by an independent parser: TypeScript declaration emit and decorators beyond what TypeScript reads, Vue, Svelte, HTML, Markdown, SQL, C#, Kotlin, C and C++, Python beyond `ast`, PowerShell, Dockerfile, Terraform and the other languages; they have the formatter's own safety check and the reparse by `sudsy lint`.

## Result

Panics: 0. Files refused by the formatter safety check: 2 of the non-C# repositories (prettier test inputs `no-semi/imports.js` and `comments/method_types.ts`, a row of `docs/ai/bugs.md`; such a file is kept as it is and reported). Independent trees (touched files compared after `format`, per language; originals the parser rejects not counted): JS/TS/JSX 14,981 (15 originals rejected), Java 3,778, Rust 1,133, CSS/SCSS/Less 895, shell 396, Ruby 306, Go 3, and Python `ast`, JSON, YAML, TOML and XML as before. What differs is a formatter bug and in `docs/ai/bugs.md` or fixed: the open ones are JS files with `;`-less directives, `a < b > c` and instantiation expressions, comments lost in JS call arguments and a JS cast comment, the Less rows of `bugs.md`; Java comments at the end of a file are lost until the fix of the other step lands. `fix_trees` lists tree changes after `fix` to read (Java and JS: unused imports and the same JS rows). The 6 unstable files are Rust files of vercel-next.js; the 32 `fix_unstable` files are 13 Java files of junit5, 3 prettier test inputs and 16 next.js files (6 Rust, the rest `page.js` under the options `init` imports), all in `docs/ai/bugs.md`. `crashes` are parse errors of files that are not valid in the language Sudsy reads them as (Flow, Python 2, template syntax, test inputs that are wrong on purpose, an empty or non-UTF-8 file) plus the open rows below.

Open findings, each with its input in `docs/ai/bugs.md`: Rust second format (a call that ends in a call with a closure, hug read from source columns), Java `//` comment lines after nested calls, Markdown and JS second `fix` under imported options, Python files newer than the declared `requires-python`.

## Repositories and totals

| repo                                            | commit    | files  | errors | warnings | crashes | unstable | fix_unstable | meaning_bad | fix_trees | lint_s | format_s | fix_s  |
| ----------------------------------------------- | --------- | ------ | ------ | -------- | ------- | -------- | ------------ | ----------- | --------- | ------ | -------- | ------ |
| App-vNext-Polly                                 | b00fab782 | 969    | 0      | 10092    | 0       | 0        | 0            | 0           | 0         | 21.95  | 5.31     | 57.1   |
| AutoMapper-AutoMapper                           | 79d10deec | 590    | 0      | 2        | 0       | 0        | 0            | 0           | 0         | 8.24   | 2.17     | 10.72  |
| BurntSushi-ripgrep                              | 3e85c6c14 | 157    | 2      | 9        | 3       | 0        | 0            | 0           | 0         | 0.14   | 0.56     | 0.52   |
| FluentValidation-FluentValidation               | 5903fa658 | 283    | 1      | 0        | 0       | 0        | 0            | 0           | 0         | 10.53  | 3.23     | 17.91  |
| Genymobile-scrcpy                               | c939183a7 | 158    | 4      | 52       | 0       | 0        | 0            | 0           | 0         | 0.12   | 0.63     | 0.46   |
| GoogleCloudPlatform-microservices-demo          | c7cb6d5bf | 304    | 4      | 344      | 3       | 0        | 0            | 0           | 0         | 2.26   | 1.43     | 2.94   |
| InsertKoinIO-koin                               | d486a5e87 | 707    | 0      | 108      | 0       | 0        | 0            | 0           | 0         | 0.96   | 2.26     | 3.15   |
| JamesNK-Newtonsoft.Json                         | 52fa3aef1 | 1004   | 0      | 47       | 0       | 0        | 0            | 0           | 0         | 10.2   | 1.93     | 21.26  |
| Kotlin-kotlinx.coroutines                       | 7f4d6cf24 | 1191   | 0      | 3829     | 0       | 0        | 0            | 0           | 0         | 1.13   | 4.01     | 4.19   |
| PowerShell-PSScriptAnalyzer                     | 0151b9daf | 607    | 16     | 44       | 15      | 0        | 0            | 0           | 0         | 7.95   | 3.28     | 16.11  |
| Textualize-rich                                 | 7d1483398 | 458    | 0      | 123      | 0       | 0        | 0            | 0           | 0         | 0.4    | 1.48     | 1.79   |
| actions-checkout                                | f548e57e5 | 96     | 0      | 14       | 0       | 0        | 0            | 0           | 0         | 0.08   | 0.22     | 0.21   |
| ageron-handson-ml3                              | ef1c9f5ab | 46     | 0      | 54       | 0       | 0        | 0            | 0           | 0         | 0.3    | 0.57     | 1.03   |
| akveo-ngx-admin                                 | dc6a44270 | 455    | 0      | 38       | 0       | 0        | 0            | 0           | 0         | 0.22   | 1.09     | 0.63   |
| android-architecture-samples                    | ee66e1526 | 99     | 0      | 0        | 0       | 0        | 0            | 0           | 0         | 0.09   | 0.49     | 0.3    |
| android-compose-samples                         | c7a01f04d | 718    | 37     | 16       | 3       | 0        | 0            | 0           | 0         | 0.42   | 1.64     | 1.61   |
| android-nowinandroid                            | 2982e63cb | 535    | 2      | 31       | 0       | 0        | 0            | 0           | 0         | 0.34   | 1.72     | 0.94   |
| ansible-ansible-examples                        | b50586543 | 190    | 10     | 59       | 0       | 0        | 0            | 0           | 0         | 0.07   | 0.27     | 0.13   |
| apache-commons-lang                             | 102eeb642 | 695    | 0      | 8        | 6       | 0        | 0            | 0           | 0         | 0.19   | 1.73     | 1.07   |
| apollographql-apollo-server                     | 89486b20b | 238    | 0      | 46       | 0       | 0        | 0            | 0           | 0         | 0.33   | 0.98     | 1.61   |
| argoproj-argocd-example-apps                    | 8088f4c0d | 86     | 0      | 0        | 0       | 0        | 0            | 0           | 0         | 0.04   | 0.17     | 0.06   |
| axios-axios                                     | a13830481 | 496    | 0      | 64       | 0       | 0        | 0            | 0           | 0         | 0.55   | 1.27     | 2.08   |
| bufbuild-protovalidate                          | 804b60872 | 305    | 0      | 2        | 0       | 0        | 0            | 0           | 0         | 0.24   | 0.68     | 0.74   |
| charmbracelet-bubbletea                         | f510168f1 | 185    | 0      | 0        | 0       | 0        | 0            | 0           | 0         | 0.07   | 0.13     | 0.2    |
| charmbracelet-glow                              | 6ede681f6 | 53     | 0      | 1        | 0       | 0        | 0            | 0           | 0         | 0.07   | 0.06     | 0.13   |
| coreybutler-nvm-windows                         | 6421542e8 | 47     | 0      | 2        | 0       | 0        | 0            | 0           | 0         | 0.07   | 0.21     | 0.21   |
| dahlbyk-posh-git                                | bbc5ac380 | 48     | 0      | 32       | 0       | 0        | 0            | 0           | 0         | 0.1    | 0.24     | 0.28   |
| datacharmer-test_db                             | 56a76a99e | 25     | 0      | 70       | 0       | 0        | 0            | 0           | 0         | 0.21   | 5.83     | 6.55   |
| date-fns-date-fns                               | a9739fb3e | 2061   | 1      | 174      | 3       | 0        | 0            | 0           | 0         | 2.26   | 5.65     | 8.17   |
| dbt-labs-jaffle-shop                            | 5beb145b0 | 27     | 0      | 0        | 0       | 0        | 0            | 0           | 0         | 0.06   | 0.2      | 0.12   |
| django-django                                   | c896b3e53 | 3569   | 8      | 364      | 15      | 0        | 0            | 0           | 0         | 5.57   | 7.73     | 11.42  |
| docker-awesome-compose                          | 503c0dcef | 359    | 60     | 85       | 6       | 0        | 0            | 0           | 0         | 1.79   | 0.62     | 2.15   |
| docker-library-golang                           | e98a74d1f | 30     | 0      | 9        | 0       | 0        | 0            | 0           | 0         | 0.04   | 0.07     | 0.08   |
| docker-library-postgres                         | 431640c75 | 73     | 0      | 102      | 0       | 0        | 0            | 0           | 0         | 0.12   | 0.23     | 0.37   |
| dotnet-architecture-eShopOnWeb                  | 4da821211 | 332    | 0      | 0        | 0       | 0        | 0            | 0           | 0         | 6.09   | 2.44     | 9.29   |
| elk-zone-elk                                    | dd8bd81de | 497    | 0      | 134      | 0       | 0        | 0            | 0           | 0         | 0.2    | 1.05     | 0.74   |
| encode-httpx                                    | e347fb5e9 | 101    | 0      | 140      | 0       | 0        | 0            | 0           | 0         | 0.14   | 0.28     | 0.41   |
| expressjs-express                               | 43fca52d2 | 170    | 8      | 7        | 6       | 0        | 0            | 0           | 0         | 0.18   | 0.96     | 0.79   |
| facebook-react                                  | edae846a9 | 6209   | 75     | 631      | 174     | 0        | 0            | 0           | 0         | 5.29   | 24.43    | 27.19  |
| fastai-fastbook                                 | 971f0289c | 96     | 0      | 2935     | 0       | 0        | 0            | 0           | 0         | 0.32   | 0.8      | 2.04   |
| fastify-fastify                                 | 683453c47 | 399    | 3      | 16       | 0       | 0        | 0            | 0           | 0         | 0.76   | 2.12     | 3.41   |
| fmtlib-fmt                                      | eff23ba49 | 49     | 0      | 47       | 0       | 0        | 0            | 0           | 0         | 0.15   | 0.44     | 0.49   |
| geerlingguy-ansible-for-devops                  | 86e1bf800 | 189    | 0      | 36       | 0       | 0        | 0            | 0           | 0         | 0.06   | 0.11     | 0.12   |
| geerlingguy-ansible-role-docker                 | 5daab4957 | 25     | 33     | 17       | 0       | 0        | 0            | 0           | 0         | 0.03   | 0.06     | 0.05   |
| gin-gonic-gin                                   | eb4d4b52e | 123    | 0      | 1        | 0       | 0        | 0            | 0           | 0         | 0.18   | 0.19     | 0.55   |
| golang-example                                  | 7f05d2178 | 56     | 0      | 4        | 0       | 0        | 0            | 0           | 0         | 0.15   | 0.31     | 0.36   |
| google-googletest                               | 29c6d6314 | 80     | 0      | 92       | 0       | 0        | 0            | 0           | 0         | 0.2    | 0.64     | 0.74   |
| google-gson                                     | 2bc8b5ea5 | 310    | 0      | 15       | 0       | 0        | 0            | 0           | 0         | 0.11   | 1.0      | 0.45   |
| googleapis-googleapis                           | fc38bc195 | 8629   | 0      | 46       | 0       | 0        | 0            | 0           | 0         | 4.07   | 13.32    | 11.61  |
| gothinkster-angular-realworld-example-app       | a7a19c511 | 80     | 0      | 6        | 0       | 0        | 0            | 0           | 0         | 0.05   | 0.08     | 0.1    |
| graphql-graphql-js                              | 32e9bf174 | 573    | 0      | 53       | 0       | 0        | 0            | 0           | 0         | 0.73   | 1.03     | 2.02   |
| graphql-swapi-graphql                           | 8c0bf5868 | 50     | 0      | 0        | 0       | 0        | 0            | 0           | 0         | 0.13   | 0.23     | 0.28   |
| grpc-ecosystem-grpc-gateway                     | ccbd7fb7b | 617    | 0      | 10       | 0       | 0        | 0            | 0           | 0         | 0.59   | 1.4      | 2.52   |
| guzzle-guzzle                                   | ba6574fd9 | 34     | 0      | 3        | 0       | 0        | 0            | 0           | 0         | 0.24   | 0.43     | 0.55   |
| h5bp-html5-boilerplate                          | 7fa0bd6c9 | 52     | 0      | 10       | 0       | 0        | 0            | 0           | 0         | 0.06   | 0.12     | 0.15   |
| hashicorp-learn-terraform-provision-eks-cluster | 20816e4bc | 8      | 0      | 0        | 0       | 0        | 0            | 0           | 0         | 0.02   | 0.03     | 0.03   |
| heartcombo-devise                               | 05811fb83 | 222    | 73     | 23       | 27      | 0        | 0            | 0           | 0         | 0.11   | 0.44     | 0.23   |
| heroku-node-js-getting-started                  | d33649d5e | 14     | 0      | 0        | 0       | 0        | 0            | 0           | 0         | 0.04   | 0.08     | 0.12   |
| heroku-python-getting-started                   | 561bc55e4 | 29     | 0      | 1        | 0       | 0        | 0            | 0           | 0         | 0.06   | 0.04     | 0.08   |
| heroku-ruby-getting-started                     | ca4d54f40 | 62     | 0      | 0        | 0       | 0        | 0            | 0           | 0         | 0.06   | 0.11     | 0.08   |
| huntabyte-shadcn-svelte                         | 23daf0e26 | 6067   | 0      | 158      | 0       | 0        | 0            | 0           | 0         | 0.99   | 8.43     | 4.4    |
| jakevdp-PythonDataScienceHandbook               | d66231454 | 171    | 1      | 14       | 0       | 0        | 0            | 0           | 0         | 0.48   | 0.98     | 1.64   |
| jbogard-MediatR                                 | 1fad4c7a3 | 213    | 0      | 3        | 0       | 0        | 0            | 0           | 0         | 5.8    | 1.44     | 9.18   |
| jekyll-jekyll                                   | 97c3bdc82 | 647    | 17     | 56       | 15      | 0        | 0            | 0           | 0         | 0.56   | 1.18     | 1.65   |
| jesseduffield-lazygit                           | 2edbc5edc | 2909   | 3      | 73       | 3       | 0        | 0            | 0           | 0         | 1.88   | 3.2      | 8.09   |
| jessfraz-dockerfiles                            | 8ff991327 | 248    | 0      | 279      | 0       | 0        | 0            | 0           | 0         | 0.18   | 0.52     | 0.36   |
| jqlang-jq                                       | 5c001b18d | 45     | 2      | 31       | 3       | 0        | 0            | 0           | 0         | 0.07   | 0.15     | 0.24   |
| junegunn-fzf                                    | ed173e71e | 139    | 0      | 21       | 0       | 0        | 0            | 0           | 0         | 0.21   | 0.38     | 0.66   |
| junit-team-junit5                               | d33f47993 | 2161   | 1      | 13       | 3       | 0        | 13           | 0           | 0         | 0.85   | 5.25     | 3.09   |
| ktorio-ktor-samples                             | 2725b11d1 | 353    | 5      | 604      | 6       | 0        | 0            | 0           | 0         | 0.28   | 0.66     | 0.66   |
| kubernetes-examples                             | 22934a040 | 428    | 7      | 255      | 6       | 0        | 0            | 0           | 0         | 0.18   | 0.54     | 0.61   |
| kubernetes-sigs-kustomize                       | 046e4a161 | 1370   | 9      | 274      | 6       | 0        | 0            | 0           | 0         | 0.7    | 1.92     | 2.47   |
| laravel-laravel                                 | f32d7019c | 33     | 0      | 2        | 0       | 0        | 0            | 0           | 0         | 0.05   | 0.07     | 0.09   |
| lodash-lodash                                   | 2b5e6f739 | 84     | 37     | 218      | 0       | 0        | 0            | 0           | 0         | 0.54   | 1.57     | 2.53   |
| massgravel-Microsoft-Activation-Scripts         | 6cfd6f455 | 13     | 0      | 0        | 0       | 0        | 0            | 0           | 0         | 0.11   | 0.2      | 0.28   |
| microsoft-vscode-extension-samples              | ea85cf901 | 1079   | 0      | 18       | 0       | 0        | 0            | 0           | 0         | 0.63   | 2.56     | 1.63   |
| mybatis-mybatis-3                               | 6738ef988 | 2077   | 0      | 5        | 0       | 0        | 0            | 0           | 0         | 0.44   | 3.76     | 1.78   |
| nestjs-nest                                     | 50e2c1928 | 2797   | 11     | 387      | 6       | 0        | 0            | 0           | 0         | 0.86   | 2.01     | 2.93   |
| nlohmann-json                                   | 322063822 | 639    | 19     | 121      | 9       | 0        | 0            | 0           | 0         | 0.53   | 1.78     | 3.21   |
| nvm-sh-nvm                                      | 585b6ec91 | 54     | 5      | 145      | 12      | 0        | 0            | 0           | 0         | 0.18   | 0.32     | 0.54   |
| ohmyzsh-ohmyzsh                                 | f8277e504 | 450    | 20     | 80       | 6       | 0        | 0            | 0           | 0         | 0.28   | 0.86     | 0.88   |
| pallets-click                                   | 08b803cf3 | 138    | 0      | 141      | 0       | 0        | 0            | 0           | 0         | 0.16   | 0.31     | 0.48   |
| pallets-flask                                   | 49943b5a9 | 138    | 6      | 8        | 3       | 0        | 0            | 0           | 0         | 0.16   | 0.31     | 0.29   |
| pester-Pester                                   | d59a2c985 | 379    | 0      | 8        | 0       | 0        | 0            | 0           | 0         | 3.96   | 1.96     | 6.26   |
| prettier-prettier                               | 182e1a3e5 | 7304   | 1816   | 2284     | 3135    | 0        | 3            | 0           | 0         | 2.54   | 10.08    | 5.84   |
| psf-black                                       | 573c81eb4 | 542    | 592    | 8907     | 102     | 0        | 0            | 0           | 0         | 0.51   | 1.24     | 1.82   |
| psf-requests                                    | 3c7baaa05 | 71     | 0      | 28       | 0       | 0        | 0            | 0           | 0         | 0.18   | 0.29     | 0.43   |
| pytest-dev-pytest                               | 83fd69e14 | 339    | 0      | 97       | 0       | 0        | 0            | 0           | 0         | 0.29   | 0.39     | 0.8    |
| python-poetry-poetry                            | d78a33f98 | 693    | 0      | 37       | 0       | 0        | 0            | 0           | 0         | 0.61   | 1.52     | 1.99   |
| rack-rack                                       | 9ea4721aa | 137    | 8      | 106      | 6       | 0        | 0            | 0           | 0         | 0.26   | 0.63     | 0.66   |
| reddit-archive-reddit                           | 753b17407 | 711    | 3784   | 660      | 651     | 0        | 0            | 0           | 0         | 0.57   | 1.6      | 1.93   |
| redis-redis                                     | 15d19442c | 732    | 6      | 615      | 0       | 0        | 0            | 0           | 0         | 0.27   | 1.75     | 0.87   |
| reduxjs-redux                                   | 82edd722b | 322    | 2      | 146      | 0       | 0        | 0            | 0           | 0         | 1.15   | 2.81     | 3.64   |
| rubocop-rubocop                                 | aeecee7ea | 2177   | 267    | 296      | 0       | 0        | 0            | 0           | 0         | 1.73   | 2.52     | 5.03   |
| rust-lang-mdBook                                | 656301c92 | 665    | 13     | 35       | 9       | 0        | 0            | 0           | 0         | 0.26   | 0.96     | 1.16   |
| scrapy-scrapy                                   | d2052b866 | 603    | 20     | 148      | 6       | 0        | 0            | 0           | 0         | 0.32   | 0.6      | 0.94   |
| serilog-serilog                                 | 38627ab98 | 451    | 10     | 1        | 3       | 0        | 0            | 0           | 0         | 7.2    | 1.69     | 14.11  |
| sidekiq-sidekiq                                 | 57a3e3629 | 274    | 12     | 56       | 0       | 0        | 0            | 0           | 0         | 0.14   | 0.64     | 0.68   |
| sinatra-sinatra                                 | 2e3f79139 | 184    | 0      | 48       | 0       | 0        | 0            | 0           | 0         | 0.15   | 0.47     | 0.54   |
| sindresorhus-got                                | c196ad006 | 218    | 1      | 0        | 0       | 0        | 0            | 0           | 0         | 0.38   | 1.24     | 1.45   |
| spf13-cobra                                     | adbc88139 | 61     | 0      | 2        | 0       | 0        | 0            | 0           | 0         | 0.1    | 0.22     | 0.32   |
| spf13-viper                                     | 528f7416c | 54     | 23     | 16       | 0       | 0        | 0            | 0           | 0         | 0.07   | 0.1      | 0.14   |
| spring-projects-spring-petclinic                | 6b2ad3e46 | 97     | 1      | 17       | 3       | 0        | 0            | 0           | 0         | 0.31   | 0.44     | 0.78   |
| sqlalchemy-alembic                              | a10b6da89 | 144    | 1      | 54       | 3       | 0        | 0            | 0           | 0         | 0.22   | 0.33     | 0.51   |
| sqlalchemy-mako                                 | 14889bc0f | 110    | 24     | 221      | 33      | 0        | 0            | 0           | 0         | 0.09   | 0.21     | 0.17   |
| sqlfluff-sqlfluff                               | 7b0270317 | 6615   | 2848   | 3247     | 987     | 0        | 0            | 0           | 0         | 6.27   | 17.66    | 15.32  |
| square-moshi                                    | 889013ec2 | 171    | 0      | 160      | 0       | 0        | 0            | 0           | 0         | 0.21   | 0.72     | 0.65   |
| square-okhttp                                   | 0d4911ee3 | 787    | 0      | 57       | 0       | 0        | 0            | 0           | 0         | 0.53   | 2.59     | 2.25   |
| stretchr-testify                                | 87a7b9d57 | 80     | 0      | 1        | 0       | 0        | 0            | 0           | 0         | 0.13   | 0.16     | 0.42   |
| sveltejs-kit                                    | cc9f767c5 | 3177   | 2      | 356      | 3       | 0        | 0            | 0           | 0         | 0.7    | 4.78     | 2.35   |
| sveltejs-realworld                              | df7967080 | 53     | 0      | 7        | 0       | 0        | 0            | 0           | 0         | 0.03   | 0.03     | 0.05   |
| symfony-demo                                    | f42980c69 | 86     | 0      | 10       | 0       | 0        | 0            | 0           | 0         | 0.05   | 0.18     | 0.07   |
| terraform-aws-modules-terraform-aws-eks         | 25c846a38 | 170    | 0      | 26       | 0       | 0        | 0            | 0           | 0         | 0.23   | 0.61     | 1.06   |
| terraform-aws-modules-terraform-aws-vpc         | de96717ff | 111    | 0      | 12       | 0       | 0        | 0            | 0           | 0         | 0.24   | 0.43     | 0.81   |
| tiangolo-fastapi                                | 05e6df7e9 | 3032   | 3      | 2092     | 0       | 0        | 0            | 0           | 0         | 4.92   | 13.1     | 17.83  |
| tiangolo-full-stack-fastapi-template            | 7578e890e | 229    | 0      | 12       | 0       | 0        | 0            | 0           | 0         | 0.28   | 0.57     | 0.68   |
| tokio-rs-axum                                   | de3d9b526 | 441    | 3      | 0        | 3       | 0        | 0            | 0           | 0         | 0.23   | 0.98     | 1.3    |
| tomastrajan-angular-ngrx-material-starter       | 3d95daa95 | 215    | 0      | 4        | 0       | 0        | 0            | 0           | 0         | 0.17   | 0.26     | 0.31   |
| toml-lang-toml                                  | beacf5736 | 9      | 0      | 21       | 0       | 0        | 0            | 0           | 0         | 0.04   | 0.1      | 0.14   |
| twbs-bootstrap                                  | ace67b724 | 506    | 2      | 53       | 0       | 0        | 0            | 0           | 0         | 0.41   | 1.21     | 0.77   |
| vercel-next.js                                  | 7225f6786 | 30277  | 80     | 708      | 46      | 6        | 16           | 0           | 0         | 6.86   | 17.2     | 18.97  |
| vuejs-core                                      | 6a04291c8 | 642    | 1      | 674      | 3       | 0        | 0            | 0           | 0         | 0.38   | 0.64     | 1.12   |
| vuejs-pinia                                     | 855b71be1 | 320    | 0      | 149      | 0       | 0        | 0            | 0           | 0         | 0.25   | 0.87     | 0.89   |
| vuejs-vitepress                                 | 40b2e0907 | 249    | 0      | 7        | 0       | 0        | 0            | 0           | 0         | 0.11   | 0.19     | 0.48   |
| TOTAL                                           | 124 repos | 121561 | 9999   | 44332    | 5332    | 6        | 32           | 0           | 0         | 156.63 | 242.59   | 403.91 |

## Lint findings

### Lint, false positives (sampled)

15. **false positive** · Dockerfile · `copy-from-unknown-stage` (warning). Input: `FROM alpine` / `COPY --from=gloursdocker/docker / /`. Docker accepts an image name in `--from`. Expected: no finding. Hits: 26 findings (docker-awesome-compose), 10 of 10 sampled are false positives. **Fixed.**

16. **false positive** · Markdown · `from-first` (error). Input: a `dockerfile` fence in a `.md` file whose first line is `RUN true`. The fence is checked as a whole file. Expected: fence snippets are fragments (or not checked). Hits: 87 findings (nvm, fastapi docs in ten languages, vercel-next.js), 10 of 10 sampled are false positives. **Fixed.**

17. **false positive** · Markdown · `yield-outside-function` (warning) and `invalid-syntax` (error). Input: a `python` fence with `burgers = await get_burgers(2)`. Fences are checked as whole files. Hits: 75 and 70 findings (fastapi docs fences; black docs). Sampled false positives: 5 of 10 and 6 of 10. **Fixed.**

18. **false positive** · CSS, Sass, Less, Markdown · `at-rule-no-unknown` (warning). Input: `@use "a" as *;` in a `.css` file. Also `@value` (CSS Modules), and Sass or Less in Markdown fences. Expected: a dialect per file or fence. Hits: 53 findings; 10 of 10 sampled are false positives. **Fixed.**

19. **false positive** · CSS · `property-no-unknown` (warning). Input (`.module.css`): `.a { composes: b from "c.css"; }`. Also SCSS map keys (`"danger": (`) in Markdown fences. Hits: 62 findings; 7 of 10 sampled are false positives (3 unsure: IE hacks such as `*zoom`). **Fixed** (IE hacks such as `*zoom` stay reported).

20. **false positive** · SCSS · `no-invalid-position-at-import-rule` (error). Input: `a { b: c; }` / `@import "x";` in a `.scss` file. Sass accepts `@import` anywhere. Hits: 17 findings (jekyll, petclinic, docker, vercel-next.js); 10 of 10 sampled are false positives. **Fixed.**

21. **false positive** · Markdown · `no-missing-space-atx` (warning). Input: `# T`, blank line, `- #20 item`. The line is a list item, not a heading. Hits: 22 findings (react `rust-port-orchestrator-log.md`, Polly CHANGELOG, fastapi test data); 10 of 10 sampled are false positives. **Fixed.**

22. **false positive** · Markdown · `no-empty-links` (warning). Input: `- [Draft]()`. An empty destination is mdBook's draft chapter syntax in `SUMMARY.md`. Hits: 23 findings; 3 of 10 sampled are false positives (the others are real empty links). **Fixed.**

23. **false positive, check the decision** · Python · flake8 `# noqa` comments are not honoured. Inputs: `def f(x=[]):  # noqa: B006` (`mutable-argument-default`), `import os  # noqa: F811` / `import os` (`redeclared-variable`), `getattr(x, "__call__", None)  # noqa: B004` (`hasattr-call`). Hits: fastapi (7 hasattr-call, 1 mutable default), requests (1 redeclared). Decide first whether Sudsy should honour `noqa` (its suppression syntax is in `docs/ai/rules/engine.md`).

24. **false positive** · Python · `no-duplicate-case` (error). Input: `match x:` / `    case 1 if x:` / `        pass` / `    case 1 if not x:` / `        pass`. Guarded cases are not duplicates. Hits: 21 findings (django, black); 7 of 10 sampled are false positives. **Fixed.**

25. **false positive** · Python · `forward-annotation-syntax-error` (error). Input: `def f(a: "int" "str") -> None:`. Python joins implicit string concatenation, so the annotation is `"intstr"`. Hits: 16 findings (black); 10 of 10 sampled are false positives. **Fixed.**

26. **false positive** · `.editorconfig` · `invalid-property-value` (warning). Input: `csharp_style_var_for_built_in_types = true:hint`. The `value:severity` form is valid Roslyn syntax. Hits: 19 findings (MediatR 5 of 10 sampled false positives; the nvm values are real errors). **Fixed.**

27. **false positive** · C# · `no-self-assign` (warning). Input: `var p = new B { T = T };`. The left side is a member of the new object, not a self assignment. Hits: 34 findings in the sweep; 1 of 10 sampled (App-vNext/Polly). Reproduced on a standalone `.cs` file. **Fixed.**

28. **false positive** · Dockerfile · `no-secret-in-env` (warning). Input: `ARG USERNAME=vscode`. A user name is not a secret. Hits: 1 (jekyll `.devcontainer/Dockerfile`). **Fixed.**

29. **false positive** · Python · `undefined-variable` (warning). Input: `x = frozendict()`. `frozendict` is a built-in from Python 3.15 (PEP 814); the default target does not know it. Hits: 2 of 10 sampled (django). The rule has 9,495 findings in the sweep, most of them correct. **Fixed.**

Rules where most sampled findings were false positives: `from-first`, `at-rule-no-unknown`, `no-invalid-position-at-import-rule`, `no-missing-space-atx`, `no-missing-references` (Django and Flask template tags inside attribute values), `copy-from-unknown-stage`, `forward-annotation-syntax-error`, `invalid-syntax` (6 of 10), `no-invalid-position-declaration` (SCSS maps in fences), `invalid-runs-on` (6 of 6, GitHub-hosted labels only; org runner labels are valid, not reproduced standalone), `property-no-unknown`, `no-duplicate-case`, `syntax-error` (7 of 10: templates, Flow, JSONC, Logstash), `hasattr-call` (7 of 8, the `noqa` case). Half-false-positive rules: `function-call-in-default` (FastAPI `Depends` and `Default`), `redeclared-variable`, `yield-outside-function`, `attribute-allowed-values` (template tags), `invalid-property-value`.

## Lint sample verdicts

Method: for each rule with findings, up to 10 findings spread over the rule's list across the repos. Each was read with its source line and the two lines above it (five lines were saved at sweep time, so a verdict needs that much context). Correct, false positive, or unsure. Bundles, minified vendor code and control-flow rules often showed too little context, so they are unsure. Counts are from the summaries; the verdicts are from the samples.

| rule                                                | findings | sampled | correct | false positive | unsure |
| --------------------------------------------------- | -------: | ------: | ------: | -------------: | -----: |
| `undefined-variable`                                |     9495 |      10 |       6 |              2 |      2 |
| `syntax-error`                                      |     1535 |      10 |       2 |              7 |      1 |
| `redeclared-variable`                               |      964 |      10 |       4 |              5 |      1 |
| `no-useless-expression`                             |      740 |      10 |       8 |              2 |      0 |
| `function-call-in-default`                          |      571 |      10 |       5 |              5 |      0 |
| `quote-variable`                                    |      552 |      10 |      10 |              0 |      0 |
| `no-empty-block`                                    |      430 |      10 |       7 |              1 |      2 |
| `no-empty-catch`                                    |      328 |      10 |       8 |              0 |      2 |
| `no-constant-condition`                             |      213 |      10 |      10 |              0 |      0 |
| `require-yield`                                     |      155 |      10 |      10 |              0 |      0 |
| `no-func-assign`                                    |      124 |      10 |       6 |              0 |      4 |
| `no-constant-comparison`                            |      114 |      10 |       9 |              0 |      1 |
| `f-string-missing-placeholders`                     |      101 |      10 |      10 |              0 |      0 |
| `cd-without-exit`                                   |       97 |      10 |      10 |              0 |      0 |
| `from-first`                                        |       87 |      10 |       0 |             10 |      0 |
| `no-control-regex`                                  |       84 |      10 |       8 |              0 |      2 |
| `no-fallthrough`                                    |       83 |      10 |       1 |              0 |      9 |
| `unreachable-code`                                  |       80 |      10 |       1 |              0 |      9 |
| `yield-outside-function`                            |       75 |      10 |       5 |              5 |      0 |
| `invalid-syntax`                                    |       70 |      10 |       2 |              6 |      2 |
| `property-no-unknown`                               |       62 |      10 |       0 |              7 |      3 |
| `percent-format-positional-count-mismatch`          |       56 |      10 |      10 |              0 |      0 |
| `no-self-compare`                                   |       55 |      10 |       7 |              0 |      3 |
| `at-rule-no-unknown`                                |       53 |      10 |       0 |             10 |      0 |
| `return-outside-function`                           |       47 |      10 |       9 |              1 |      0 |
| `quote-command-substitution`                        |       43 |      10 |       8 |              2 |      0 |
| `no-unsafe-finally`                                 |       42 |      10 |      10 |              0 |      0 |
| `attribute-allowed-values`                          |       35 |      10 |       5 |              5 |      0 |
| `no-self-assign`                                    |       34 |      10 |       6 |              1 |      3 |
| `undefined-export`                                  |       32 |      10 |       9 |              0 |      1 |
| `mutable-argument-default`                          |       30 |      10 |       9 |              1 |      0 |
| `no-empty-pattern`                                  |       29 |      10 |      10 |              0 |      0 |
| `redundant-tuple-in-exception-handler`              |       28 |      10 |      10 |              0 |      0 |
| `no-duplicate-keys`                                 |       27 |      10 |      10 |              0 |      0 |
| `copy-from-unknown-stage`                           |       26 |      10 |       0 |             10 |      0 |
| `json-cmd-entrypoint`                               |       25 |      10 |      10 |              0 |      0 |
| `invalid-escape-sequence`                           |       24 |      10 |      10 |              0 |      0 |
| `no-empty-links`                                    |       23 |      10 |       7 |              3 |      0 |
| `no-missing-space-atx`                              |       22 |      10 |       0 |             10 |      0 |
| `no-duplicate-case`                                 |       21 |      10 |       0 |              7 |      3 |
| `no-missing-references`                             |       20 |      10 |       0 |             10 |      0 |
| `no-debugger`                                       |       19 |      10 |       8 |              2 |      0 |
| `invalid-property-value`                            |       19 |      10 |       5 |              5 |      0 |
| `no-broad-catch`                                    |       18 |      10 |      10 |              0 |      0 |
| `no-invalid-position-at-import-rule`                |       17 |      10 |       0 |             10 |      0 |
| `shadowed-variable`                                 |       16 |      10 |      10 |              0 |      0 |
| `no-loss-of-precision`                              |       16 |      10 |      10 |              0 |      0 |
| `forward-annotation-syntax-error`                   |       16 |      10 |       0 |             10 |      0 |
| `no-eval`                                           |       14 |      10 |      10 |              0 |      0 |
| `getter-return`                                     |       13 |      10 |       1 |              0 |      9 |
| `no-sparse-arrays`                                  |       12 |      10 |      10 |              0 |      0 |
| `quote-at-expansion`                                |       11 |      10 |      10 |              0 |      0 |
| `no-compare-neg-zero`                               |       10 |      10 |       8 |              0 |      2 |
| `no-duplicate-id`                                   |        9 |       9 |       5 |              0 |      4 |
| `no-deprecated-attr`                                |        9 |       9 |       9 |              0 |      0 |
| `hasattr-call`                                      |        8 |       8 |       1 |              7 |      0 |
| `pipefail-shell`                                    |        8 |       8 |       8 |              0 |      0 |
| `ineffective-access-modifier`                       |        8 |       8 |       8 |              0 |      0 |
| `type-comparison`                                   |        7 |       7 |       7 |              0 |      0 |
| `assert-false`                                      |        7 |       7 |       7 |              0 |      0 |
| `test-and-or`                                       |        7 |       7 |       7 |              0 |      0 |
| `string-dot-format-missing-arguments`               |        7 |       7 |       0 |              0 |      7 |
| `no-invalid-position-declaration`                   |        7 |       7 |       0 |              7 |      0 |
| `no-import-assign`                                  |        7 |       7 |       7 |              0 |      0 |
| `cached-method`                                     |        6 |       6 |       6 |              0 |      0 |
| `no-misleading-character-class`                     |        6 |       6 |       1 |              1 |      4 |
| `string-dot-format-extra-positional-arguments`      |        6 |       6 |       6 |              0 |      0 |
| `no-regex-spaces`                                   |        6 |       6 |       6 |              0 |      0 |
| `invalid-runs-on`                                   |        6 |       6 |       0 |              6 |      0 |
| `bare-raise-outside-handler`                        |        5 |       5 |       0 |              0 |      5 |
| `no-unexpected-multiline`                           |        5 |       5 |       5 |              0 |      0 |
| `string-dot-format-extra-named-arguments`           |        5 |       5 |       5 |              0 |      0 |
| `no-class-assign`                                   |        4 |       4 |       4 |              0 |      0 |
| `no-dupe-else-if`                                   |        4 |       4 |       3 |              1 |      0 |
| `declaration-block-no-duplicate-custom-properties`  |        4 |       4 |       4 |              0 |      0 |
| `use-isnan`                                         |        4 |       4 |       4 |              0 |      0 |
| `media-feature-name-no-unknown`                     |        3 |       3 |       3 |              0 |      0 |
| `no-shadow-restricted-names`                        |        3 |       3 |       0 |              0 |      3 |
| `no-irregular-whitespace`                           |        3 |       3 |       3 |              0 |      0 |
| `declaration-block-no-shorthand-property-overrides` |        3 |       3 |       3 |              0 |      0 |
| `use-before-define`                                 |        3 |       3 |       0 |              0 |      3 |
| `no-dupe-class-members`                             |        3 |       3 |       0 |              0 |      3 |
| `find-xargs-print0`                                 |        2 |       2 |       0 |              0 |      2 |
| `no-const-assign`                                   |        2 |       2 |       2 |              0 |      0 |
| `empty-title`                                       |        2 |       2 |       2 |              0 |      0 |
| `mixed-regexp-capture-types`                        |        2 |       2 |       2 |              0 |      0 |
| `iterate-ls-output`                                 |        2 |       2 |       2 |              0 |      0 |
| `is-literal`                                        |        2 |       2 |       2 |              0 |      0 |
| `percent-format-extra-named-arguments`              |        2 |       2 |       2 |              0 |      0 |
| `percent-format-missing-argument`                   |        2 |       2 |       2 |              0 |      0 |
| `valid-typeof`                                      |        2 |       2 |       0 |              0 |      2 |
| `inline-comment`                                    |        1 |       1 |       1 |              0 |      0 |
| `no-process`                                        |        1 |       1 |       1 |              0 |      0 |
| `require-default-prop`                              |        1 |       1 |       1 |              0 |      0 |
| `no-secret-in-env`                                  |        1 |       1 |       0 |              1 |      0 |
| `function-linear-gradient-no-nonstandard-direction` |        1 |       1 |       1 |              0 |      0 |
| `doctype-html`                                      |        1 |       1 |       1 |              0 |      0 |
| `no-ls-grep`                                        |        1 |       1 |       1 |              0 |      0 |
| `invalid-expression`                                |        1 |       1 |       1 |              0 |      0 |
| `late-future-import`                                |        1 |       1 |       0 |              0 |      1 |
| `useless-access-modifier`                           |        1 |       1 |       1 |              0 |      0 |
| `no-async-promise-executor`                         |        1 |       1 |       1 |              0 |      0 |
| `trap-expands-now`                                  |        1 |       1 |       1 |              0 |      0 |
| `no-invalid-double-slash-comments`                  |        1 |       1 |       1 |              0 |      0 |
| `no-octal`                                          |        1 |       1 |       1 |              0 |      0 |
| **all 105 rules**                                   |    17008 |     725 |     472 |            160 |     93 |

## Not run

- Meaning of languages without an independent parser on the host (Vue, Svelte, HTML, Markdown, SQL, C#, Kotlin, C/C++ and others, see Independent trees) is only checked by the formatter's own safety check and by `sudsy lint` on the result.
- Lint verdicts are judged from five lines of context per sample; unsure rows need the full file.
- The Django `location__point__union` sample of `undefined-variable` did not reproduce in a standalone file; it is counted as unsure.
