#!/usr/bin/env bash
# First-use sweep: sudsy with default settings (no sudsy.yaml) on pinned, shallow clones of well-known repos.
#   scripts/first-use.sh [NAME...]    every repo, or only the named ones
# Per repo, under $CARGO_TARGET_DIR/firstuse: NAME.summary.json (counts, findings per rule, steps with exit,
# wall time and peak memory, unstable and refused files, crashes), NAME.samples.json (up to 10 findings per
# rule with their source lines), NAME.check.json, and evidence/NAME/ (the original file of each crash,
# unstable and refused file, read from git). The clone is deleted after its run. The table prints at the end.
# A repo with its own sudsy.yaml is skipped.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
. scripts/lib/slot.sh
BIN="$CARGO_TARGET_DIR/release/sudsy"
export SUDSY_CSHARP_WORKER="${SUDSY_CSHARP_WORKER:-$PWD/workers/csharp/Sudsy.Worker/bin/Release/net10.0/Sudsy.Worker.dll}"
ROOT="$CARGO_TARGET_DIR/firstuse"
mkdir -p "$ROOT/evidence"

# name, clone URL, commit (the default branch's HEAD when pinned)
REPOS='
facebook-react https://github.com/facebook/react edae846a9a17442c00429f2b15375afbfa0376c9
vercel-next.js https://github.com/vercel/next.js 7225f6786c09b75a375b15c3d26fb9afc970e86e
microsoft-vscode-extension-samples https://github.com/microsoft/vscode-extension-samples ea85cf9019d7d777b666445e6988a712096e0cd9
expressjs-express https://github.com/expressjs/express 43fca52d28a422c8be48fd489cbd4f2d6152bab6
sindresorhus-got https://github.com/sindresorhus/got c196ad006b5c5c21717bafb93a384e68d2f33998
psf-requests https://github.com/psf/requests 3c7baaa05ab4aa49cc819ce3a819d260de19c157
pallets-flask https://github.com/pallets/flask 49943b5a94413a530761350f04e896f76e8d620e
django-django https://github.com/django/django c896b3e536e55ca6cf55515b236ba11cfda072b0
tiangolo-fastapi https://github.com/tiangolo/fastapi 05e6df7e906c3decba377c37548019973f40bf15
psf-black https://github.com/psf/black 573c81eb4628d376165c6c4f6e2893801c150d0f
golang-example https://github.com/golang/example 7f05d217867b2af52b0a28c6d1c91df97e1b5b39
spf13-cobra https://github.com/spf13/cobra adbc8813901bba65827259daa8e22ff94ec1f30e
gin-gonic-gin https://github.com/gin-gonic/gin eb4d4b52e5a0cf794e915ac2a62f0b0e3c631fa8
spring-projects-spring-petclinic https://github.com/spring-projects/spring-petclinic 6b2ad3e46f086bcafdb102314a605e837f582e1e
square-okhttp https://github.com/square/okhttp 0d4911ee38e0a896e114fd4fda104e1c073fec6d
jbogard-MediatR https://github.com/jbogard/MediatR 1fad4c7a35c8dd4e733a0f8d43e28eddc1aa5f5b
App-vNext-Polly https://github.com/App-vNext/Polly b00fab782b8021b944034cb2f199dd2c0a20b7eb
ohmyzsh-ohmyzsh https://github.com/ohmyzsh/ohmyzsh f8277e5043302a15094bedffcaca48e497fbcbac
nvm-sh-nvm https://github.com/nvm-sh/nvm 585b6ec91531c2f6c8e8239bc532d33f45ba4c26
docker-awesome-compose https://github.com/docker/awesome-compose 503c0dcef31b07fb77b2d4c5556bfafdf86f4f1a
kubernetes-examples https://github.com/kubernetes/examples 22934a040acbb0c0aa103023ccbd871507bf17f6
actions-checkout https://github.com/actions/checkout f548e57e544e1ff5a4c46bf1e1b8685f8e4a348a
twbs-bootstrap https://github.com/twbs/bootstrap ace67b724759f376250f6ac0a64c7b386a27f86f
h5bp-html5-boilerplate https://github.com/h5bp/html5-boilerplate 7fa0bd6c9e6818d11a1a7efad56fe715ae56d848
BurntSushi-ripgrep https://github.com/BurntSushi/ripgrep 3e85c6c148fdce38a99ceeb9d2780dc7b03b4a4f
rust-lang-mdBook https://github.com/rust-lang/mdBook 656301c9210f3efd5f9434f360fff854a01c6ec5
toml-lang-toml https://github.com/toml-lang/toml beacf57367482eeb6dcd6e14f6a234b4f1c38bcf
jekyll-jekyll https://github.com/jekyll/jekyll 97c3bdc822df9d5bea4c269b29a28de5a5e29d70
sinatra-sinatra https://github.com/sinatra/sinatra 2e3f79139154b8bfdaad7ad516f35dcb0e70446a
lodash-lodash https://github.com/lodash/lodash 2b5e6f7399a7b48005140b5d5c6bc6c0e62919a8
axios-axios https://github.com/axios/axios a1383048173f3f790a3ec5d35dccad653b241bd4
prettier-prettier https://github.com/prettier/prettier 182e1a3e5202925294cb91e56dc49ca13707102b
nestjs-nest https://github.com/nestjs/nest 50e2c19281fdcd2667d2667dfc4b907b376b851b
vuejs-core https://github.com/vuejs/core 6a04291c82f6e4f82864d5ac3b13970862d8bf91
pallets-click https://github.com/pallets/click 08b803cf32ceb2ae6a772c62d5da42757a897d44
encode-httpx https://github.com/encode/httpx e347fb5e93b91f7cf63a575f595f33db8d90fe20
pytest-dev-pytest https://github.com/pytest-dev/pytest 83fd69e144595ccf5e54511e43880e0e93649b71
scrapy-scrapy https://github.com/scrapy/scrapy d2052b866c35f036d00307b80208b47ba1f9aa6f
junegunn-fzf https://github.com/junegunn/fzf ed173e71e44b2a5fa6264ecf232a153dee6994d0
spf13-viper https://github.com/spf13/viper 528f7416c4b56a4948673984b190bf8713f0c3c4
charmbracelet-bubbletea https://github.com/charmbracelet/bubbletea f510168f189558d57c36ea990c4509c7ba9778f1
google-gson https://github.com/google/gson 2bc8b5ea5b4a229e07f7823325434c91219633ac
apache-commons-lang https://github.com/apache/commons-lang 102eeb6425493777fedd5a7176c8369f82885bf8
mybatis-mybatis-3 https://github.com/mybatis/mybatis-3 6738ef988052233d57ca78532a1dbc14d459ca5d
JamesNK-Newtonsoft.Json https://github.com/JamesNK/Newtonsoft.Json 52fa3aef1f2cadcd3a3f874251eddc98d3efbbaa
serilog-serilog https://github.com/serilog/serilog 38627ab985779523e99ec97b517e523af14fb663
AutoMapper-AutoMapper https://github.com/AutoMapper/AutoMapper 79d10deec5881a617c38e7373f354694044bf83d
fmtlib-fmt https://github.com/fmtlib/fmt eff23ba49edc3346823ceaecd4b1dde164371544
nlohmann-json https://github.com/nlohmann/json 322063822f66533bb81ef8e938fd07e5f6394917
google-googletest https://github.com/google/googletest 29c6d63146d587e062217a5dfbbbaaedfab04f9e
terraform-aws-modules-terraform-aws-vpc https://github.com/terraform-aws-modules/terraform-aws-vpc de96717ffa9ef9315ea14687055c0d53f85db5c6
terraform-aws-modules-terraform-aws-eks https://github.com/terraform-aws-modules/terraform-aws-eks 25c846a384bc66d16cc801d2f851431deb38de5d
hashicorp-learn-terraform-provision-eks-cluster https://github.com/hashicorp/learn-terraform-provision-eks-cluster 20816e4bcc757a242ba9be7544401a22b45b055e
geerlingguy-ansible-for-devops https://github.com/geerlingguy/ansible-for-devops 86e1bf80098239cd995d54217585e8d61117d2e7
ansible-ansible-examples https://github.com/ansible/ansible-examples b50586543c6c4be907fdc88f9f78a2b35d2a895f
geerlingguy-ansible-role-docker https://github.com/geerlingguy/ansible-role-docker 5daab495728fb2b6fa35613039bd26b4034cf414
gothinkster-angular-realworld-example-app https://github.com/gothinkster/angular-realworld-example-app a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c
tomastrajan-angular-ngrx-material-starter https://github.com/tomastrajan/angular-ngrx-material-starter 3d95daa95b5a53798f33b390815bdccad733995e
akveo-ngx-admin https://github.com/akveo/ngx-admin dc6a442704bfef34b776b5eb15faf852d9e2f75c
laravel-laravel https://github.com/laravel/laravel f32d7019cbd0ab0c378b3154c551d0c60c553ebc
symfony-demo https://github.com/symfony/demo f42980c690b4bf335fa41bbafdb075bb67b719c2
guzzle-guzzle https://github.com/guzzle/guzzle ba6574fd975ab16f87dc356729a36777c03851e8
redis-redis https://github.com/redis/redis 15d19442c4cd02add8763c858b19d549684eada9
jqlang-jq https://github.com/jqlang/jq 5c001b18d7237cce1fdba63608732163f978dd23
sqlalchemy-mako https://github.com/sqlalchemy/mako 14889bc0feacd12102ee61f0769677be2fddbc1b
sqlalchemy-alembic https://github.com/sqlalchemy/alembic a10b6da895bcde34afbe4c31a14c39b8daac01ca
reddit-archive-reddit https://github.com/reddit-archive/reddit 753b17407e9a9dca09558526805922de24133d53
vuejs-pinia https://github.com/vuejs/pinia 855b71be1a9a9ffad3630fb84a69545faf6c563a
vuejs-vitepress https://github.com/vuejs/vitepress 40b2e090772ac11eac358d25ec92ee435fc2adbd
elk-zone-elk https://github.com/elk-zone/elk dd8bd81de35e71682bf02b151fa4b5f16c2ba4d5
sveltejs-realworld https://github.com/sveltejs/realworld df796708040f5200ec572b28ab7f88ecee5794dd
sveltejs-kit https://github.com/sveltejs/kit cc9f767c505d50609bc40fd8c4a09795d5111a01
huntabyte-shadcn-svelte https://github.com/huntabyte/shadcn-svelte 23daf0e26e65e247e49a18b9757b19c4f95437e0
GoogleCloudPlatform-microservices-demo https://github.com/GoogleCloudPlatform/microservices-demo c7cb6d5bfd6ea3aed768634ebbcb98cb7a523712
argoproj-argocd-example-apps https://github.com/argoproj/argocd-example-apps 8088f4c0d970abb09e250248cc97e35623447cb5
kubernetes-sigs-kustomize https://github.com/kubernetes-sigs/kustomize 046e4a1610746b2c8223985b1190463f56c9f2f7
pester-Pester https://github.com/pester/Pester d59a2c98533db8bc36dc8589611e7600bed96931
dahlbyk-posh-git https://github.com/dahlbyk/posh-git bbc5ac380018239e0ac70411a59f4e367ca87f2d
PowerShell-PSScriptAnalyzer https://github.com/PowerShell/PSScriptAnalyzer 0151b9dafd1a7ba4279e0deeb03f04661223e629
sidekiq-sidekiq https://github.com/sidekiq/sidekiq 57a3e36295a3c3b40481006fd301ed42aaf71682
rubocop-rubocop https://github.com/rubocop/rubocop aeecee7ea6a7affb3fe47c82e58beafb819f3b00
heartcombo-devise https://github.com/heartcombo/devise 05811fb8366edd08874111d0f6fb44543e1c91ef
Kotlin-kotlinx.coroutines https://github.com/Kotlin/kotlinx.coroutines 7f4d6cf2414937b50291df6169a69afbaf9c5a20
square-moshi https://github.com/square/moshi 889013ec2edb8d8034902662a1dc8c4f3b3f8111
InsertKoinIO-koin https://github.com/InsertKoinIO/koin d486a5e8748f90db43f939e227083f2bd2c47c12
android-nowinandroid https://github.com/android/nowinandroid 2982e63cb691ad49cd009aab43dc206fee6699c2
android-architecture-samples https://github.com/android/architecture-samples ee66e1526b84c026615df032c705842b7d2a521f
android-compose-samples https://github.com/android/compose-samples c7a01f04dcd2010935a1e11bec3da5c59f55f6a2
googleapis-googleapis https://github.com/googleapis/googleapis fc38bc195c0db21fbf363f2b6d824b191e7496d1
grpc-ecosystem-grpc-gateway https://github.com/grpc-ecosystem/grpc-gateway ccbd7fb7bc86af79e49f04b351542fb40a28dbfe
bufbuild-protovalidate https://github.com/bufbuild/protovalidate 804b6087217194c7827e0d63bf2f6ae70d01f41b
graphql-graphql-js https://github.com/graphql/graphql-js 32e9bf17471d67652ba418fb92835a6dbfdb25f5
apollographql-apollo-server https://github.com/apollographql/apollo-server 89486b20b528db5c4dee9af2b84aa72bd7a70248
graphql-swapi-graphql https://github.com/graphql/swapi-graphql 8c0bf5868f11fe84942548180751fceeb36bd606
heroku-node-js-getting-started https://github.com/heroku/node-js-getting-started d33649d5edae61fc766fe6d47e530c475c05a7a0
heroku-python-getting-started https://github.com/heroku/python-getting-started 561bc55e4aaf22f98c040611fd613994547b31bb
heroku-ruby-getting-started https://github.com/heroku/ruby-getting-started ca4d54f4071967352690d0c5673a2060ca1f570a
dbt-labs-jaffle-shop https://github.com/dbt-labs/jaffle-shop 5beb145b00f5465ec759cfcdd9745e858818cf95
sqlfluff-sqlfluff https://github.com/sqlfluff/sqlfluff 7b027031736b3be4965ef8f32aa797dc9cc93129
datacharmer-test_db https://github.com/datacharmer/test_db 56a76a99ec409d70764319a97fa426f7ecaa1ffe
coreybutler-nvm-windows https://github.com/coreybutler/nvm-windows 6421542e836619c8aa281965bb094dfc6845e364
massgravel-Microsoft-Activation-Scripts https://github.com/massgravel/Microsoft-Activation-Scripts 6cfd6f455ffb4983ce567231d800f08c44c39f00
Genymobile-scrcpy https://github.com/Genymobile/scrcpy c939183a7cdca4599cee337e60bc0e147b6c9828
jakevdp-PythonDataScienceHandbook https://github.com/jakevdp/PythonDataScienceHandbook d66231454ef753818dc9213c9b5942e067266966
ageron-handson-ml3 https://github.com/ageron/handson-ml3 ef1c9f5ab11083584635b9b3a7846f49c58a6084
fastai-fastbook https://github.com/fastai/fastbook 971f0289c3d0bda81868d3c028a832c6ee380b58
docker-library-postgres https://github.com/docker-library/postgres 431640c75318610961eabb6417cd3ea8140c643f
jessfraz-dockerfiles https://github.com/jessfraz/dockerfiles 8ff991327fd1c68369c2fb576215d0eabffca0e1
docker-library-golang https://github.com/docker-library/golang e98a74d1f6a5b16e68983748388a74a6a7e411f8
'

# One sudsy step: runs the binary with its arguments in the clone and appends "label exit wall_s peak_kb"
# to the repo's .meas file. Peak memory is the largest child's max RSS (no /usr/bin/time here).
PYRUN='import resource, subprocess, sys, time
out, err = sys.argv[1], sys.argv[2]
t = time.monotonic()
with open(out, "wb") as o, open(err, "wb") as e:
    rc = subprocess.call(sys.argv[3:], stdin=subprocess.DEVNULL, stdout=o, stderr=e)
print(rc, f"{time.monotonic() - t:.2f}", resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)'

# The summarizer: `table ROOT` prints the table; `summary ROOT NAME URL SHA STATUS BIN DIR` writes one repo's
# summary, its samples and evidence (run in the clone, before it is deleted).
PYSUM='import collections, json, pathlib, re, subprocess, sys

R = pathlib.Path(sys.argv[2])
if sys.argv[1] == "table":
    rows = [json.loads(p.read_text()) for p in sorted(R.glob("*.summary.json"))]
    cols = ["repo", "status", "files", "errors", "warnings", "crashes", "unstable", "refused",
            "check_s", "check_MB", "format_s", "format_MB", "fmtcheck_s"]
    print("| " + " | ".join(cols) + " |")
    print("|" + "---|" * len(cols))
    tot = collections.Counter()
    for r in rows:
        st = r["steps"]
        vals = [r["repo"], r["status"], r["files"], r["errors"], r["warnings"], len(r["crashes"]) + len(r["crashes_unattributed"]),
                r["unstable"]["count"], r["refused"]["count"], st.get("check", {}).get("wall_s"),
                st.get("check", {}).get("peak_mb"), st.get("format", {}).get("wall_s"),
                st.get("format", {}).get("peak_mb"), st.get("fmtcheck", {}).get("wall_s")]
        for i in list(range(2, 8)) + [8, 10, 12]:
            tot[cols[i]] += vals[i] or 0
        print("| " + " | ".join("-" if v is None else str(v) for v in vals) + " |")
    total = ["TOTAL", f"{len(rows)} repos"] + [tot[c] for c in cols[2:8]] + [tot["check_s"], "max", tot["format_s"], "max", tot["fmtcheck_s"]]
    print("| " + " | ".join(str(v) for v in total) + " |")
    sys.exit(0)

mode, root, name, url, sha, status, binp, dirp = sys.argv[1:9]
ev = R / "evidence" / name


def text(p):
    try:
        return pathlib.Path(p).read_text(errors="replace")
    except OSError:
        return ""


def git_show(path):
    return subprocess.run(["git", "-C", dirp, "show", f"HEAD:{path}"], capture_output=True).stdout.decode(errors="replace")


def keep(path):
    dst = ev / path
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(subprocess.run(["git", "-C", dirp, "show", f"HEAD:{path}"], capture_output=True).stdout)


PANIC = re.compile(r"panicked|fatal|stack overflow|abort|segmentation fault|SIGSEGV|SIGABRT", re.I)
REFUSED = re.compile(r"file not changed|refus|could not format|not written|safety", re.I)
ERRLINE = re.compile(r"^error: (?:\"(.+?)\"|([^\"\n]+?)): ")


def err_entries(err):
    out = []
    for line in err.splitlines():
        m = ERRLINE.match(line)
        if m:
            out.append((m.group(1) or m.group(2), line.strip()[:300]))
    return out
PROBE = {"check": ["check", "--format", "json"], "format": ["format", "--check"], "fmtcheck": ["format", "--check"]}
PROBE_CAP = 1500

steps = {}
for line in text(f"{root}/{name}.meas").splitlines():
    p = line.split()
    if len(p) == 4:
        steps[p[0]] = {"exit": int(p[1]), "wall_s": float(p[2]), "peak_mb": round(int(p[3]) / 1024, 1)}
errs = {k: text(f"{root}/{name}.{k}.err") for k in ("check", "format", "fmtcheck")}
files, tracked = None, []
if status == "swept":
    m = re.search(r"(\d+) file\(s\) checked", errs["check"])
    files = int(m.group(1)) if m else None
    # Back to the pinned tree, so probes and evidence see the original files.
    subprocess.run(["git", "-C", dirp, "checkout", "-q", "--", "."])
    tracked = [f for f in subprocess.run(["git", "-C", dirp, "ls-files", "-z"], capture_output=True, text=True).stdout.split("\0") if f]

try:
    cj = json.loads(text(f"{root}/{name}.check.json") or "{}")
except json.JSONDecodeError:
    cj = {}
diags = cj.get("diagnostics", [])
per_rule = collections.Counter(d.get("rule") for d in diags)

# Crashes: a step with exit above 1 or a panic-like line. A file error names its file in the steps
# stderr ("error: PATH: ..."); a panic names none, so that step runs on each tracked file alone
# (up to PROBE_CAP files). A bigger repo without a named file lists the step as unattributed.
# kind: refused (the safety check of the formatter kept the file), panic, parse-error (not valid input).
crashes, unattributed = [], []
tracked_set = set(tracked)
for label in ("check", "format", "fmtcheck"):
    if label not in steps:
        continue
    panic = next((l.strip()[:300] for l in errs[label].splitlines() if PANIC.search(l)), "")
    if steps[label]["exit"] <= 1 and not panic:
        continue
    named = [(p, m) for p, m in err_entries(errs[label]) if p in tracked_set]
    if named and not panic:
        for f, msg in named:
            kind = "refused" if "file not changed" in msg else "parse-error"
            crashes.append({"step": label, "file": f, "exit": steps[label]["exit"], "kind": kind, "message": msg})
            keep(f)
        continue
    if not tracked or len(tracked) > PROBE_CAP:
        unattributed.append({"step": label, "exit": steps[label]["exit"], "message": panic})
        continue
    for f in tracked:
        r = subprocess.run([binp, *PROBE[label], f], cwd=dirp, capture_output=True, stdin=subprocess.DEVNULL)
        e = r.stderr.decode(errors="replace")
        p = next((l.strip()[:300] for l in e.splitlines() if PANIC.search(l)), "")
        if r.returncode > 1 or p:
            crashes.append({"step": label, "file": f, "exit": r.returncode, "kind": "panic" if p else "parse-error",
                            "message": p or e.strip()[-300:]})
            keep(f)

# Unstable: files the second format run still wants to change.
unstable = [l[len("would reformat "):].strip() for k in ("fmtcheck.out", "fmtcheck.err")
            for l in text(f"{root}/{name}.{k}").splitlines() if l.startswith("would reformat ")]
# Refused: the safety check of the formatter kept the original file (a diagnostic or a crash of kind refused).
refused = sorted({c["file"] for c in crashes if c["kind"] == "refused"} |
                 {d["path"] for d in diags if REFUSED.search(d.get("message", ""))})
for path in unstable[:20]:
    keep(path)

# Samples: up to 10 findings per rule, spread over the findings of the rule, with source lines around each.
by_rule = collections.defaultdict(list)
for d in diags:
    by_rule[d.get("rule")].append(d)
samples = []
for rule, ds in sorted(by_rule.items(), key=lambda kv: str(kv[0])):
    k = min(10, len(ds))
    picks = [ds[0]] if k == 1 else [ds[round(i * (len(ds) - 1) / (k - 1))] for i in range(k)]
    for d in picks:
        line = d.get("range", {}).get("start", {}).get("line", 1)
        src = git_show(d["path"]).splitlines() if status == "swept" else []
        samples.append({"rule": rule, "path": d["path"], "line": line, "message": d.get("message"),
                        "context": src[max(0, line - 3):line + 2]})
(R / f"{name}.samples.json").write_text(json.dumps(samples, indent=1) + "\n")

summary = {
    "repo": name, "url": url, "commit": sha, "status": status, "files": files,
    "errors": cj.get("summary", {}).get("errors"), "warnings": cj.get("summary", {}).get("warnings"),
    "findings_per_rule": dict(per_rule.most_common()), "steps": steps,
    "unstable": {"count": len(unstable), "files": unstable[:50]},
    "refused": {"count": len(refused), "files": refused[:50]},
    "crashes": crashes, "crashes_unattributed": unattributed,
}
(R / f"{name}.summary.json").write_text(json.dumps(summary, indent=1) + "\n")
print(f"{name}: {status}, files {files}, crashes {len(crashes)}, unattributed {len(unattributed)}, "
      f"unstable {len(unstable)}, refused {len(refused)}")
'

sweep() {
  local name=$1 url=$2 sha=$3
  local dir="$ROOT/$name" meas="$ROOT/$name.meas" status
  rm -rf "$dir" "$meas" "$ROOT/evidence/$name"
  mkdir -p "$dir"
  if ! (
    git -C "$dir" init -q && git -C "$dir" remote add origin "$url" &&
      git -C "$dir" fetch -q --depth 1 origin "$sha" && git -C "$dir" checkout -q FETCH_HEAD
  ) 2>"$ROOT/$name.clone.err"; then
    status=clone-failed
  elif [ -e "$dir/sudsy.yaml" ] || [ -e "$dir/sudsy.yml" ]; then
    status=skipped-own-sudsy-yaml
  else
    status=swept
    (
      cd "$dir" || exit 1
      run() {
        local label=$1 out=$2 err=$3
        shift 3
        echo "$label $(python3 -I -c "$PYRUN" "$out" "$err" "$BIN" "$@")" >>"$meas"
      }
      run check "$ROOT/$name.check.json" "$ROOT/$name.check.err" check --format json
      run format "$ROOT/$name.format.out" "$ROOT/$name.format.err" format
      run fmtcheck "$ROOT/$name.fmtcheck.out" "$ROOT/$name.fmtcheck.err" format --check
    )
  fi
  python3 -I -c "$PYSUM" summary "$ROOT" "$name" "$url" "$sha" "$status" "$BIN" "$dir"
  rm -rf "$dir"
}

while read -r name url sha; do
  [ -n "$name" ] || continue
  if [ "$#" -gt 0 ] && ! printf '%s\n' "$@" | grep -qx "$name"; then
    continue
  fi
  sweep "$name" "$url" "$sha"
done <<<"$REPOS"

python3 -I -c "$PYSUM" table "$ROOT"
