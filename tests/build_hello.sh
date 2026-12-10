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

# set -e would exit at the assignment on failure, making the exit code
# check below dead code; suspend it so the failure path can report.
set +e
build_output_path="$(ncbuild build --store "$store_dir")"
build_exit_code=$?
set -e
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

# Rebuild the same recipe and inputs: the store path must be the same,
# and the rebuild must replace the path wholesale, so a stale file
# planted after the first build does not survive it.
stale_file="$build_output_path/stale-from-previous-build.txt"
touch "$stale_file"
rebuild_output_path="$(ncbuild build --store "$store_dir")"
if [ "$rebuild_output_path" != "$build_output_path" ]; then
  echo "Failed: rebuild produced $rebuild_output_path, expected $build_output_path"
  exit 1
fi
if [ -f "$stale_file" ]; then
  echo "Failed: $stale_file survived the rebuild"
  exit 1
fi
if [ ! "$(cat "$filepath")" == "$expected" ]; then
  echo "Content of $filepath does not match expected '$expected' after rebuild"
  echo "Found: $(cat "$filepath")"
  exit 1
fi

# The recipe uses a relative input, so the same recipe checked out at a
# different path must build to the same store path.
second_checkout="$(mktemp -d)"
cp -r "$SCRIPTPATH/../examples/hello/." "$second_checkout/"
second_output_path="$(cd "$second_checkout" && ncbuild build --store "$store_dir")"
if [ "$second_output_path" != "$build_output_path" ]; then
  echo "Failed: second checkout produced $second_output_path, expected $build_output_path"
  rm -rf "$second_checkout"
  exit 1
fi
if [ ! -f "$second_output_path/hello.txt" ]; then
  echo "Failed: $second_output_path/hello.txt not found"
  rm -rf "$second_checkout"
  exit 1
fi
rm -rf "$second_checkout"

echo "Test passed"
