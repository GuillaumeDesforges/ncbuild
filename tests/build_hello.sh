#!/usr/bin/env bash

set -e

echo "Start integration test: build_hello"

SCRIPTPATH="$( cd -- "$(dirname "$0")" >/dev/null 2>&1 ; pwd -P )"

cd "$SCRIPTPATH/.."
cargo build --release
export PATH="$PATH:$SCRIPTPATH/../target/release"

cd "$SCRIPTPATH/../examples/hello"

store_dir="$(mktemp -d)"
trap 'rm -rf "$store_dir"' EXIT

build_output_path="$(ncbuild build --store "$store_dir")"
build_exit_code=$?
echo "$build_output_path"

if [ $build_exit_code -ne 0 ]; then
  echo "Build failed"
  exit 1
fi

filepath="$build_output_path/hello.txt"
if [ ! -f "$filepath" ]; then
  echo "Failed: $filepath not found"
  exit 1
fi

expected="hello world"
if [ ! "$(cat "$filepath")" == "$expected" ]; then
  echo "Content of $filepath does not match expected '$expected'"
  echo "Found: $(cat "$filepath")"
  exit 1
fi

# Rebuild the same recipe and inputs: the store path must be the
# same, and the rebuild is a cache hit — the output already exists,
# so the build is skipped instead of rerun.
rebuild_err="$(mktemp)"
trap 'rm -rf "$store_dir" "$rebuild_err"' EXIT
rebuild_output_path="$(ncbuild build --store "$store_dir" 2>"$rebuild_err")"
if [ "$rebuild_output_path" != "$build_output_path" ]; then
  echo "Failed: rebuild produced $rebuild_output_path, expected $build_output_path"
  exit 1
fi
if ! grep -q "Recipe hello is up to date at $build_output_path" "$rebuild_err"; then
  echo "Failed: the rebuild was not skipped as up to date"
  cat "$rebuild_err"
  exit 1
fi
if [ ! "$(cat "$filepath")" == "$expected" ]; then
  echo "Content of $filepath does not match expected '$expected' after rebuild"
  echo "Found: $(cat "$filepath")"
  exit 1
fi

echo "Test passed"
