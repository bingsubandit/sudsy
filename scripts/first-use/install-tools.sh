#!/usr/bin/env bash
# The independent parsers of trees.py in $1 (default $CARGO_TARGET_DIR/tools), from the toolchains on PATH:
# ruby 3.4.6, go 1.26.12, a Temurin JDK 21, php 8.4 with composer, node 24 and cargo; the versions of
# docs/ai/first-use.md. The nightly installs the toolchains with the setup actions, then runs this.
#   scripts/first-use/install-tools.sh [DIR]
set -euo pipefail
cd "$(dirname "$0")/../.."
T=$(realpath -m "${1:-${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR or pass DIR}/tools}")
mkdir -p "$T/php"
want() { # NAME ACTUAL PREFIX
  case "$2" in "$3"*) ;; *) echo "install-tools: $1 is '$2', the pin is '$3'" >&2 && exit 1 ;; esac
}
want ruby "$(ruby -e 'print RUBY_VERSION')" 3.4.6
want go "$(go env GOVERSION)" go1.26.12
ln -sfn "$(ruby -e 'print RbConfig::CONFIG["prefix"]')" "$T/ruby"
ln -sfn "$(go env GOROOT)" "$T/go"
ln -sfn "$(dirname "$(dirname "$(readlink -f "$(command -v java)")")")" "$T/jdk"
printf '#!/bin/sh\nexec php "$@"\n' >"$T/php/php"
chmod +x "$T/php/php"
# (the go dump is built once; GOCACHE and GOPATH are the ones trees.py sets)
GOCACHE="$T/gocache" GOPATH="$T/gopath" go build -o "$T/go-dump" scripts/first-use/dump.go
mkdir -p "$T/node"
cp scripts/first-use/node/package.json scripts/first-use/node/package-lock.json "$T/node/"
(cd "$T/node" && npm ci --silent --no-audit --no-fund)
if [ ! -x "$T/shfmt" ]; then
  arch=$(uname -m | sed 's/x86_64/amd64/; s/aarch64/arm64/')
  curl -fsSL -o "$T/shfmt" "https://github.com/mvdan/sh/releases/download/v3.14.1/shfmt_v3.14.1_linux_$arch"
  chmod +x "$T/shfmt"
fi
if [ ! -d "$T/php-parser/vendor" ]; then
  rm -rf "$T/php-parser"
  git clone -q --depth 1 --branch v5.7.0 https://github.com/nikic/PHP-Parser "$T/php-parser"
  (cd "$T/php-parser" && composer install -q --no-dev --no-interaction)
fi
CARGO_TARGET_DIR="$T/rustdump/target" cargo build -q --release --manifest-path scripts/first-use/rustdump/Cargo.toml
echo "tools in $T"
