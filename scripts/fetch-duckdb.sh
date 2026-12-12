#!/usr/bin/env bash
# Downloads the pinned DuckDB library, checks both SHA-256 hashes, and puts it
# next to the binaries in target/debug and target/release (where the data
# worker and the tests load it from). Linux x86_64 only; Windows uses
# fetch-duckdb.ps1. The hashes must match crates/dgd-dataworker/src/duck.rs.
set -euo pipefail

VERSION="1.5.4"
ZIP_SHA256="838d98a85e697bab9935010c88a8c67d3312ccedcab4cb4a0ba01da65113bb70"
LIB_SHA256="d7f30ef2ef4b813edb94ce82906329cc689672624a4161617ea33431040ce174"
URL="https://github.com/duckdb/duckdb/releases/download/v${VERSION}/libduckdb-linux-amd64.zip"

root="$(cd "$(dirname "$0")/.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

curl --fail --location --silent --show-error --retry 3 -o "$work/duckdb.zip" "$URL"
echo "$ZIP_SHA256  $work/duckdb.zip" | sha256sum --check --quiet
unzip -q -o "$work/duckdb.zip" libduckdb.so -d "$work/lib"
echo "$LIB_SHA256  $work/lib/libduckdb.so" | sha256sum --check --quiet

for profile in debug release; do
  mkdir -p "$target/$profile"
  install -m 0644 "$work/lib/libduckdb.so" "$target/$profile/libduckdb.so"
done
echo "DuckDB $VERSION verified and copied to $target/{debug,release}"
