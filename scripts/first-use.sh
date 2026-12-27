#!/usr/bin/env bash
# First-use sweep: sudsy with default options on pinned, shallow clones of well-known repos. Per repo:
#   init --yes, lint, format, format again (stable?), format --check, then on the pristine tree fix (safe
#   fixes) and fix again (stable?), and the same with fix --unsafe. The clone is only read and written by sudsy: no repo script, build, hook
#   or install runs; the independent meaning checks (below) read the files with parsers.
#   scripts/first-use.sh [--shard I/N] [--ratchet] [NAME...]    every repo, or only the named ones (set FIRSTUSE_ALL=1: all languages)
# Per repo, under $CARGO_TARGET_DIR/firstuse: NAME.summary.json (counts, findings per rule, steps with exit,
# wall time and peak memory, stderr messages per step, skipped files, unstable files of format and fix, crashes,
# parse and meaning checks), NAME.samples.json (up to 10 findings per rule with their source lines),
# NAME.lint.json, and evidence/NAME/ (the original file of each crash, unstable, refused and flagged file, read
# from git; flagged files also as PATH.format.after or PATH.fix.after). The clone is deleted after its run.
# The table prints at the end. A repo with its own sudsy.yaml is skipped.
# Meaning: after format and after fix, each touched file is compared with its original by a parser that is not
# ours: Python ast (docstrings normalized), JSON, YAML, TOML and XML trees equal; Ruby, JS/TS/JSX, CSS/SCSS/Less,
# shell, Go, Java, PHP and Rust trees and the comments of every file equal (scripts/first-use/trees.py, with the
# parsers of $FIRSTUSE_TOOLS: docs/ai/first-use.md); all touched files are linted again by sudsy (reparse). Fix
# changes trees on purpose (unused imports, `is None`), so a fix's tree changes are listed to read, not counted
# as failures. Files whose original the independent parser rejects are counted per language (`orig_unparsable`).
set -uo pipefail
# Default options of a new user: the languages that are off by default stay off (the run notes their files).
# FIRSTUSE_ALL=1 turns every language on.
if [ "${FIRSTUSE_ALL:-}" = 1 ]; then export SUDSY_ENABLE_ALL_LANGUAGES=1; else unset SUDSY_ENABLE_ALL_LANGUAGES; fi
cd "$(dirname "$0")/.." || exit 1
. scripts/lib/slot.sh
# The corpus profile (optimized, with the before/after safety check): the release binary skips the check,
# so it would write damaged files and count 0 refused. Timings of this sweep are of the corpus build.
. scripts/lib/checked-bin.sh
BIN=$(checked_binary "$CARGO_TARGET_DIR") || exit 1
require_checked_binary "$BIN" || exit 1
export SUDSY_CSHARP_WORKER="${SUDSY_CSHARP_WORKER:-$PWD/workers/csharp/Sudsy.Worker/bin/Release/net10.0/Sudsy.Worker.dll}"
ROOT="$CARGO_TARGET_DIR/firstuse"
# The independent parsers of trees.py (docs/ai/first-use.md lists and pins them); without them only the checks of Python, JSON, YAML, TOML and XML run.
export FIRSTUSE_TOOLS="${FIRSTUSE_TOOLS:-$CARGO_TARGET_DIR/tools}"
if [ -d "$FIRSTUSE_TOOLS" ]; then export FIRSTUSE_TREES="$PWD/scripts/first-use/trees.py"; else echo "note: $FIRSTUSE_TOOLS missing: no independent trees for Ruby, JS/TS, CSS, shell, Go, Java, PHP, Rust" >&2; fi
mkdir -p "$ROOT/evidence"
# Options: --shard I/N (the repositories whose number modulo N is I: the nightly splits the sweep over jobs),
# --ratchet (exit 1 for a problem that is not a named row of scripts/first-use/known.tsv).
SHARD="" RATCHET=0 NAMES=() RAN=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --shard) SHARD=$2 && shift 2 ;;
    --ratchet) RATCHET=1 && shift ;;
    *) NAMES+=("$1") && shift ;;
  esac
done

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
fastify-fastify https://github.com/fastify/fastify 683453c4734ec0e15e11de66d1ce659a232a9776
reduxjs-redux https://github.com/reduxjs/redux 82edd722b27385c2a42713d4ce4b30c8cf512b5b
date-fns-date-fns https://github.com/date-fns/date-fns a9739fb3e5384a810e90d7376446f6d84ecc5029
python-poetry-poetry https://github.com/python-poetry/poetry d78a33f9881b14aa73f5ee10f967a245d9504d5c
Textualize-rich https://github.com/Textualize/rich 7d1483398facc2a90e7dd247cf5a355980fb2d97
tiangolo-full-stack-fastapi-template https://github.com/tiangolo/full-stack-fastapi-template 7578e890e346fad139e34ce8900fd6b72ef7ccb1
stretchr-testify https://github.com/stretchr/testify 87a7b9d57689f6579db2da795ab8deeab29cb724
jesseduffield-lazygit https://github.com/jesseduffield/lazygit 2edbc5edcdf0fe93cdb046454191a621ed71dcbb
charmbracelet-glow https://github.com/charmbracelet/glow 6ede681f674bf55802295860dd53cd43cdbfb50e
tokio-rs-axum https://github.com/tokio-rs/axum de3d9b5265bcf389a9e3a2763fec1b3768c56bc1
dotnet-architecture-eShopOnWeb https://github.com/dotnet-architecture/eShopOnWeb 4da8212117e87d808d4bbc7da6286fd2147ce606
FluentValidation-FluentValidation https://github.com/FluentValidation/FluentValidation 5903fa65863ec66dabf10646b9c09b33130a03e8
ktorio-ktor-samples https://github.com/ktorio/ktor-samples 2725b11d1e6ebe773a5cce1d3cf385bad08289e8
rack-rack https://github.com/rack/rack 9ea4721aa55ca62e02f2083ffa1e3a1a2cea730e
junit-team-junit5 https://github.com/junit-team/junit5 d33f47993d543c6e7c40e1e87fcc49a5e34d2fe2
'

# One sudsy step: runs the binary with its arguments in the clone and appends "label exit wall_s peak_kb"
# to the repo's .meas file. Peak memory is the largest child's max RSS (no /usr/bin/time here).
PYRUN='import resource, subprocess, sys, time
out, err = sys.argv[1], sys.argv[2]
t = time.monotonic()
with open(out, "wb") as o, open(err, "wb") as e:
    rc = subprocess.call(sys.argv[3:], stdin=subprocess.DEVNULL, stdout=o, stderr=e)
print(rc, f"{time.monotonic() - t:.2f}", resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)'

# Snapshots and meaning checks of the touched files: `snap DIR OUT` writes {path: sha1} of every modified or new
# file (sudsy.yaml aside); `mean DIR BIN EVIDENCE MODE OUT` compares each touched file with its original (git HEAD).
PYMEAN='import ast, hashlib, inspect, json, os, pathlib, subprocess, sys, tempfile, tomllib

mode = sys.argv[1]
d = pathlib.Path(sys.argv[2])


def git(*a):
    return subprocess.run(["git", "-C", str(d), *a], capture_output=True).stdout


def touched():
    names = git("ls-files", "-m", "-z").split(b"\0") + git("ls-files", "-o", "--exclude-standard", "-z").split(b"\0")
    return sorted({n.decode(errors="replace") for n in names if n and n != b"sudsy.yaml"})


if mode == "snap":
    out = {}
    for f in touched():
        try:
            out[f] = hashlib.sha1((d / f).read_bytes()).hexdigest()
        except OSError:
            pass
    pathlib.Path(sys.argv[3]).write_text(json.dumps(out))
    sys.exit(0)

binp, evroot, label, outp = sys.argv[3:7]
res = {"touched": 0, "checked": {}, "parse_broken": [], "meaning_changed": [], "comments_changed": [], "reparse_errors": []}


class Same(ast.NodeTransformer):
    # forms that mean the same: f"text" is "text" (a safe fix), del (a, b) is del a, b
    def visit_JoinedStr(self, n):
        self.generic_visit(n)
        if all(isinstance(v, ast.Constant) for v in n.values):
            return ast.Constant(value="".join(v.value for v in n.values))
        return n

    def visit_Delete(self, n):
        self.generic_visit(n)
        if len(n.targets) == 1 and isinstance(n.targets[0], ast.Tuple):
            n.targets = n.targets[0].elts
        return n


def cleandocs(t):
    t = Same().visit(t)
    for n in ast.walk(t):
        b = getattr(n, "body", None)
        if isinstance(n, ast.Constant):
            n.kind = None
        if isinstance(b, list) and b and isinstance(b[0], ast.Expr) and isinstance(getattr(b[0], "value", None), ast.Constant) \
                and isinstance(b[0].value.value, str):
            b[0].value.value = "\n".join(x.strip() for x in b[0].value.value.split("\n")).strip()
    return t


def pyval(b):
    return ast.dump(cleandocs(ast.parse(b)), indent=1)


def jsonval(b):
    return json.loads(b)


def yamlval(b):
    import yaml
    return list(yaml.safe_load_all(b))


def tomlval(b):
    return tomllib.loads(b.decode())


def xmlval(b):
    import xml.etree.ElementTree as ET

    def n(e):
        return (e.tag, sorted(e.attrib.items()), " ".join((e.text or "").split()), [n(c) for c in e], " ".join((e.tail or "").split()))
    return n(ET.fromstring(b))


TREE = {".py": ("python-ast", pyval), ".pyi": ("python-ast", pyval), ".json": ("json", jsonval),
        ".yaml": ("yaml", yamlval), ".yml": ("yaml", yamlval), ".toml": ("toml", tomlval),
        ".xml": ("xml", xmlval), ".csproj": ("xml", xmlval), ".props": ("xml", xmlval), ".targets": ("xml", xmlval)}
TREES_EXTS = {".rb", ".rake", ".js", ".jsx", ".mjs", ".cjs", ".ts", ".tsx", ".mts", ".cts", ".css", ".scss", ".less",
              ".sh", ".bash", ".go", ".java", ".php", ".rs"}
files = touched()
res["touched"] = len(files)
for f in files:
    ext = pathlib.PurePosixPath(f).suffix.lower()
    if ext not in TREE:
        continue
    try:
        new = (d / f).read_bytes()
    except OSError:
        continue
    orig = git("show", "HEAD:" + f)
    name = TREE[ext][0]
    fn = TREE[ext][1]
    try:
        a = fn(orig)
    except Exception:
        res["checked"][name + "-orig-unparsable"] = res["checked"].get(name + "-orig-unparsable", 0) + 1
        continue
    res["checked"][name] = res["checked"].get(name, 0) + 1
    try:
        b = fn(new)
    except Exception as e:
        res["parse_broken"].append({"file": f, "check": name, "message": str(e)[-200:]})
        continue
    if a != b:
        detail = ""
        if name == "python-ast":
            la, lb = pyval(orig).splitlines(), pyval(new).splitlines()
            i = next((i for i, (x, y) in enumerate(zip(la, lb)) if x != y), min(len(la), len(lb)))
            detail = "\n".join(la[max(0, i - 2):i + 3]) + "\n---\n" + "\n".join(lb[max(0, i - 2):i + 3])
        res["meaning_changed"].append({"file": f, "check": name, "detail": detail[:600]})

# The languages with an independent parser (trees.py): the touched files before and after go to two folders.
trees = pathlib.Path(os.environ["FIRSTUSE_TREES"]) if os.environ.get("FIRSTUSE_TREES") else None
if trees and trees.exists():
    with tempfile.TemporaryDirectory() as t:
        for f in files:
            if pathlib.PurePosixPath(f).suffix.lower() in TREES_EXTS:
                for side, data in (("before", git("show", "HEAD:" + f)), ("after", (d / f).read_bytes() if (d / f).exists() else None)):
                    if data is not None:
                        q = pathlib.Path(t, side, f)
                        q.parent.mkdir(parents=True, exist_ok=True)
                        q.write_bytes(data)
        r = subprocess.run(["python3", "-I", str(trees), t + "/before", t + "/after", t + "/out.json"], capture_output=True, text=True)
        if r.returncode or not pathlib.Path(t, "out.json").exists():
            res["parse_broken"].append({"file": "(trees.py)", "check": "trees", "message": (r.stderr or r.stdout)[-200:]})
        else:
            o = json.loads(pathlib.Path(t, "out.json").read_text())
            for lang, n in o["checked"].items():
                res["checked"][lang] = res["checked"].get(lang, 0) + n
            for lang, n in o["orig_unparsable"].items():
                res["checked"][lang + "-orig-unparsable"] = n
            res["parse_broken"] += o["broken"]
            res["meaning_changed"] += o["changed"]
            res["comments_changed"] += o["comments"]

# Reparse: sudsy lints every touched file again; a parse error here is a file the run left unparseable.
for i in range(0, len(files), 300):
    r = subprocess.run([binp, "lint", "--format", "json", *files[i:i + 300]], cwd=d, capture_output=True, stdin=subprocess.DEVNULL)
    for line in r.stderr.decode(errors="replace").splitlines():
        if line.startswith("error:") and "file(s) checked" not in line:
            res["reparse_errors"].append(line[:300])
for e in res["parse_broken"] + res["meaning_changed"] + res["comments_changed"]:
    if e["file"] == "(trees.py)":
        continue
    for tag, data in (("", git("show", "HEAD:" + e["file"])), (".%s.after" % label, (d / e["file"]).read_bytes())):
        dst = pathlib.Path(evroot) / (e["file"] + tag)
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_bytes(data)
for k in ("parse_broken", "meaning_changed", "comments_changed", "reparse_errors"):
    res[k] = res[k][:200]
pathlib.Path(outp).write_text(json.dumps(res, indent=1))
'

# The summarizer: `table ROOT` prints the table; `summary ROOT NAME URL SHA STATUS BIN DIR` writes one repo's
# summary, its samples and evidence (run in the clone, before it is deleted).
PYSUM='import collections, json, pathlib, re, subprocess, sys

R = pathlib.Path(sys.argv[2])
STEPS = (("format", "format"), ("fix", "fix"), ("fixunsafe", "fixu"))


def text(p):
    try:
        return pathlib.Path(p).read_text(errors="replace")
    except OSError:
        return ""


def problems(r):
    # (kind, file, message) of everything a run found; kinds that start with tree[ are changes to read, the others fail the run
    m = r.get("meaning", {})
    out = []
    for c in r["crashes"]:
        if c.get("kind") != "parse-error":
            out.append((c["kind"] + "[" + c["step"] + "]", c.get("file", ""), repr(c["message"][:160])))
    for c in r["crashes_unattributed"]:
        out.append(("crash[" + c["step"] + "]", "-", repr(c["message"][:160])))
    for f in r["refused"]["files"]:
        if not any(k == "refused[" + c["step"] + "]" and g == f for c in r["crashes"] for k, g, _ in out):
            out.append(("refused", f, ""))
    for k, key in (("second-format", "unstable"), ("second-fix", "fix_unstable"), ("second-fixunsafe", "fixu_unstable")):
        out += [(k, f, "") for f in r.get(key, {}).get("files", [])]
    for k, _ in STEPS:
        for e in m.get(k, {}).get("parse_broken", []):
            out.append(("parse-broken[" + k + "]", e["file"], e["check"] + " " + repr(e["message"][-120:])))
        for e in m.get(k, {}).get("reparse_errors", []):
            out.append(("reparse[" + k + "]", e[:200], ""))
        for e in m.get(k, {}).get("comments_changed", []):
            out.append(("comments[" + k + "]", e["file"], e["check"] + " " + e["detail"][:120]))
    for e in m.get("format", {}).get("meaning_changed", []):
        out.append(("meaning[format]", e["file"], e["check"]))
    for k in ("fix", "fixunsafe"):
        for e in m.get(k, {}).get("meaning_changed", []):
            out.append(("tree[" + k + "]", e["file"], e["check"]))
    for step, st in r["steps"].items():
        if st["exit"] > 2:  # (exit 2: files that failed, listed above by name when refused)
            out.append(("exit " + str(st["exit"]), step, ""))
    return out


# `ratchet ROOT KNOWN NAME...`: every problem of the summaries of the named repositories must be listed in KNOWN (repo TAB file TAB kind TAB bug name, a
# row of docs/ai/bugs.md); the target of each kind is 0. Prints one line per kind and per unknown problem; exit 1 when
# a problem is unknown or a known one no longer happens. A repository that could not be cloned fails the run.
if sys.argv[1] == "ratchet":
    rows = [json.loads(p.read_text()) for p in sorted(R.glob("*.summary.json")) if p.name[:-len(".summary.json")] in sys.argv[4:]]
    known = {}
    for line in pathlib.Path(sys.argv[3]).read_text().splitlines():
        if line.strip() and not line.startswith("#"):
            repo, f, kind, bug = line.split("\t")
            known[(repo, f, kind)] = bug
    bad, seen, per_kind, named = 0, set(), collections.Counter(), collections.Counter()
    for r in rows:
        if r["status"] == "clone-failed":
            print("clone-failed: " + r["repo"] + " " + text(R / (r["repo"] + ".clone.err"))[-200:].strip().replace("\n", " "))
            bad += 1
            continue
        for kind, f, msg in problems(r):
            if kind.startswith("tree["):
                continue
            key = (r["repo"], f, kind)
            per_kind[kind] += 1
            if key in known:
                seen.add(key)
                named[known[key]] += 1
            else:
                bad += 1
                print("ratchet first-use " + kind + ": " + r["repo"] + ":" + f + " is not a known bug " + msg)
    done = {r["repo"] for r in rows}
    for key, bug in known.items():
        if key[0] in done and key not in seen:
            bad += 1
            print("ratchet first-use stale: " + "/".join(key) + " (" + bug + ") no longer happens: delete its line")
    for kind, n in sorted(per_kind.items()):
        print("ratchet first-use " + kind + ": measured " + str(n) + ", target 0")
    for bug, n in sorted(named.items()):
        print("known bug " + bug + ": " + str(n) + " file(s)")
    print("ratchet first-use: " + str(len(rows)) + " repos, " + str(bad) + " unknown or stale")
    sys.exit(1 if bad else 0)
if sys.argv[1] == "table":
    rows = [json.loads(p.read_text()) for p in sorted(R.glob("*.summary.json"))]
    cols = ["repo", "status", "files", "errors", "warnings", "crashes", "unstable", "refused", "fix_unstable",
            "fixu_unstable", "parse_bad", "meaning_bad", "comments_bad", "fix_trees", "fixu_trees", "orig_unparsable", "lint_s", "lint_MB", "format_s", "format_MB", "fix_s", "fix_MB"]
    print("| " + " | ".join(cols) + " |")
    print("|" + "---|" * len(cols))
    tot = collections.Counter()
    for r in rows:
        st, m = r["steps"], r.get("meaning", {})
        vals = [r["repo"], r["status"], r["files"], r["errors"], r["warnings"], len(r["crashes"]) + len(r["crashes_unattributed"]),
                r["unstable"]["count"], r["refused"]["count"], r["fix_unstable"]["count"], r.get("fixu_unstable", {}).get("count"),
                m.get("parse_bad"), m.get("meaning_bad"), m.get("comments_bad"), m.get("fix_trees"), m.get("fixu_trees"),
                m.get("orig_unparsable"), st.get("lint", {}).get("wall_s"), st.get("lint", {}).get("peak_mb"),
                st.get("format", {}).get("wall_s"), st.get("format", {}).get("peak_mb"), st.get("fix", {}).get("wall_s"),
                st.get("fix", {}).get("peak_mb")]
        for i, c in enumerate(cols[2:], 2):
            if not c.endswith("_MB"):
                tot[c] += vals[i] or 0
        print("| " + " | ".join("-" if v is None else str(v) for v in vals) + " |")
    total = ["TOTAL", f"{len(rows)} repos"] + ["max" if c.endswith("_MB") else round(tot[c], 2) for c in cols[2:]]
    print("| " + " | ".join(str(v) for v in total) + " |")
    # Every problem, one line each: what to sort by cause.
    print("\nPROBLEMS")
    for r in rows:
        for kind, f, msg in problems(r):
            print(r["repo"] + ": " + kind + " " + f + (" " + msg if msg else ""))
    sys.exit(0)

mode, root, name, url, sha, status, binp, dirp = sys.argv[1:9]
ev = R / "evidence" / name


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
LABELS = ("init", "lint", "format", "fmt2", "fmtcheck", "fix", "fix2", "fixu", "fixu2")
PROBE = {"lint": ["lint", "--format", "json"], "format": ["format", "--check"], "fmt2": ["format", "--check"],
         "fmtcheck": ["format", "--check"], "fix": ["lint", "--format", "json"], "fix2": ["lint", "--format", "json"],
         "fixu": ["lint", "--format", "json"], "fixu2": ["lint", "--format", "json"]}
PROBE_CAP = 1500

steps = {}
for line in text(f"{root}/{name}.meas").splitlines():
    p = line.split()
    if len(p) == 4:
        steps[p[0]] = {"exit": int(p[1]), "wall_s": float(p[2]), "peak_mb": round(int(p[3]) / 1024, 1)}
errs = {k: text(f"{root}/{name}.{k}.err") for k in LABELS}
files, tracked = None, []
if status == "swept":
    m = re.search(r"(\d+) file\(s\) checked", errs["lint"])
    files = int(m.group(1)) if m else None
    # Back to the pinned tree, so probes and evidence see the original files.
    subprocess.run(["git", "-C", dirp, "checkout", "-q", "--", "."])
    tracked = [f for f in subprocess.run(["git", "-C", dirp, "ls-files", "-z"], capture_output=True, text=True).stdout.split("\0") if f]

try:
    cj = json.loads(text(f"{root}/{name}.lint.json") or "{}")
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
for label in LABELS:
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
    if not tracked or len(tracked) > PROBE_CAP or label not in PROBE:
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


def snapdiff(a, b):
    try:
        x, y = json.loads(text(f"{root}/{name}.{a}.snap")), json.loads(text(f"{root}/{name}.{b}.snap"))
    except json.JSONDecodeError:
        return []
    return sorted(k for k in set(x) | set(y) if x.get(k) != y.get(k))


# The second format or the second fix changed a file (hash of every touched file after each run).
fmt_unstable = snapdiff("f1", "f2")
fix_unstable = snapdiff("x1", "x2")
fixu_unstable = snapdiff("u1", "u2")
for path in fix_unstable[:20] + fixu_unstable[:20]:
    keep(path)
# Messages of stderr per step: paths and numbers removed, so equal reasons count together (refused, skipped, notes).
messages = {}
for label in LABELS:
    c = collections.Counter()
    for line in errs[label].splitlines():
        line = re.sub(r"^(error|warning|note): (\"[^\"]+\"|\S+?): ", r"\1: ", line.strip())
        if re.match(r"(error|warning|note)\b|\d+ file|.*(skipp|refus|safety|not changed)", line, re.I):
            c[re.sub(r"\d+", "N", line)[:200]] += 1
    c.pop("", None)
    if c:
        messages[label] = dict(c.most_common(15))
meaning = {"format": {}, "fix": {}, "fixunsafe": {}}
for k in meaning:
    try:
        meaning[k] = json.loads(text(f"{root}/{name}.mean.{k}.json") or "{}")
    except json.JSONDecodeError:
        pass
mean_sum = {
    "parse_bad": sum(len(meaning[k].get("parse_broken", [])) + len(meaning[k].get("reparse_errors", [])) for k in meaning),
    "meaning_bad": len(meaning["format"].get("meaning_changed", [])),
    "comments_bad": sum(len(meaning[k].get("comments_changed", [])) for k in meaning),
    "orig_unparsable": sum(n for k in meaning for c, n in meaning[k].get("checked", {}).items() if c.endswith("-orig-unparsable")),
    "fix_trees": len(meaning["fix"].get("meaning_changed", [])),
    "fixu_trees": len(meaning["fixunsafe"].get("meaning_changed", [])),
}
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
    "format_changed_second_run": fmt_unstable[:50],
    "fix_unstable": {"count": len(fix_unstable), "files": fix_unstable[:50]},
    "fixu_unstable": {"count": len(fixu_unstable), "files": fixu_unstable[:50]},
    "skipped": dict(collections.Counter(str(x.get("kind")) + ": " + str(x.get("reason")) for x in cj.get("skipped", []))),
    "messages": messages, "meaning": {**mean_sum, "format": meaning["format"], "fix": meaning["fix"], "fixunsafe": meaning["fixunsafe"]},
    "refused": {"count": len(refused), "files": refused[:50]},
    "crashes": crashes, "crashes_unattributed": unattributed,
    # Tracked files by extension (the name for files without one): the table of files per language is made from it.
    "files_by_ext": dict(collections.Counter(
        pathlib.PurePosixPath(f).suffix.lower() or pathlib.PurePosixPath(f).name for f in tracked)),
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
      mean() { python3 -I -c "$PYMEAN" "$@"; }
      step() { run "$1" "$ROOT/$name.$1.out" "$ROOT/$name.$1.err" "${@:2}"; }
      step init init --yes
      git add -A
      git -c user.name=x -c user.email=x@x commit -q -m init --no-verify
      run lint "$ROOT/$name.lint.json" "$ROOT/$name.lint.err" lint --format json
      step format format
      mean snap "$dir" "$ROOT/$name.f1.snap"
      step fmt2 format
      mean snap "$dir" "$ROOT/$name.f2.snap"
      step fmtcheck format --check
      mean mean "$dir" "$BIN" "$ROOT/evidence/$name" format "$ROOT/$name.mean.format.json"
      git checkout -q -- .
      step fix fix
      mean snap "$dir" "$ROOT/$name.x1.snap"
      step fix2 fix
      mean snap "$dir" "$ROOT/$name.x2.snap"
      mean mean "$dir" "$BIN" "$ROOT/evidence/$name" fix "$ROOT/$name.mean.fix.json"
      git checkout -q -- .
      step fixu fix --unsafe
      mean snap "$dir" "$ROOT/$name.u1.snap"
      step fixu2 fix --unsafe
      mean snap "$dir" "$ROOT/$name.u2.snap"
      mean mean "$dir" "$BIN" "$ROOT/evidence/$name" fixunsafe "$ROOT/$name.mean.fixunsafe.json"
      git checkout -q -- .
    )
  fi
  python3 -I -c "$PYSUM" summary "$ROOT" "$name" "$url" "$sha" "$status" "$BIN" "$dir"
  rm -rf "$dir"
}

n=0
while read -r name url sha; do
  [ -n "$name" ] || continue
  n=$((n + 1))
  if [ "${#NAMES[@]}" -gt 0 ] && ! printf '%s\n' "${NAMES[@]}" | grep -qx "$name"; then
    continue
  fi
  if [ -n "$SHARD" ] && [ $((n % ${SHARD#*/})) -ne "${SHARD%/*}" ]; then
    continue
  fi
  sweep "$name" "$url" "$sha"
  RAN+=("$name")
done <<<"$REPOS"

python3 -I -c "$PYSUM" table "$ROOT"
if [ "$RATCHET" = 1 ]; then
  python3 -I -c "$PYSUM" ratchet "$ROOT" scripts/first-use/known.tsv "${RAN[@]}"
fi
