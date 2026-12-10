#!/usr/bin/env bash

set -e

echo "Start integration test: build_graph"

SCRIPTPATH="$( cd -- "$(dirname "$0")" >/dev/null 2>&1 ; pwd -P )"

cd "$SCRIPTPATH/.."
cargo build --release
export PATH="$PATH:$SCRIPTPATH/../target/release"

cd "$SCRIPTPATH/../examples/graph"

store_dir="$(mktemp -d)"
cycle_dir="$(mktemp -d)"
trap 'rm -rf "$store_dir" "$cycle_dir"' EXIT

# First build: three recipes, hello and bye concurrently, world after
# hello reads its output through the container store.
build_output="$(ncbuild build --store "$store_dir" 2>"$store_dir/logs.txt")"
build_exit_code=$?

if [ $build_exit_code -ne 0 ]; then
  echo "Build failed"
  exit 1
fi

# One output path per recipe, dependencies first.
line_count="$(echo "$build_output" | wc -l)"
if [ "$line_count" -ne 3 ]; then
  echo "Failed: expected 3 output paths, got $line_count"
  echo "$build_output"
  exit 1
fi

hello_path="$(echo "$build_output" | grep -- '-hello$')"
bye_path="$(echo "$build_output" | grep -- '-bye$')"
world_path="$(echo "$build_output" | grep -- '-world$')"

for content in "$hello_path:$hello_path/hello.txt:hello" \
               "$bye_path:$bye_path/bye.txt:goodbye" \
               "$world_path:$world_path/world.txt:hello world"; do
  recipe_path="${content%%:*}"
  rest="${content#*:}"
  filepath="${rest%%:*}"
  expected="${rest#*:}"
  if [ ! -f "$filepath" ]; then
    echo "Failed: $filepath not found"
    exit 1
  fi
  if [ ! "$(cat "$filepath")" == "$expected" ]; then
    echo "Content of $filepath does not match expected '$expected'"
    echo "Found: $(cat "$filepath")"
    exit 1
  fi
done

# Dependencies must be built before their consumers: hello's line
# comes before world's.
if [ "$(echo "$build_output" | grep -n -- '-hello$' | cut -d: -f1)" -ge \
     "$(echo "$build_output" | grep -n -- '-world$' | cut -d: -f1)" ]; then
  echo "Failed: world's output printed before hello's"
  echo "$build_output"
  exit 1
fi

# Rebuild with unchanged recipes and inputs: every recipe is a cache
# hit, skipped as up to date, with the same output paths.
rebuild_output="$(ncbuild build --store "$store_dir" 2>"$store_dir/rebuild-logs.txt")"
if [ "$rebuild_output" != "$build_output" ]; then
  echo "Failed: rebuild produced different output paths"
  echo "$rebuild_output"
  exit 1
fi
up_to_date_count="$(grep -c "is up to date at" "$store_dir/rebuild-logs.txt")"
if [ "$up_to_date_count" -ne 3 ]; then
  echo "Failed: expected 3 up-to-date skips on rebuild, got $up_to_date_count"
  cat "$store_dir/rebuild-logs.txt"
  exit 1
fi

# A cyclic project is rejected before anything is built, with an
# error naming the cycle.
cat > "$cycle_dir/ncbuild.json" <<'EOF'
[
  {
    "name": "a",
    "build_docker_image": "bitnami/minideb",
    "depends_on": ["b"],
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out"]
  },
  {
    "name": "b",
    "build_docker_image": "bitnami/minideb",
    "depends_on": ["a"],
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out"]
  }
]
EOF
cd "$cycle_dir"
if cycle_output="$(ncbuild build --store "$store_dir" 2>&1)"; then
  echo "Failed: a cyclic project built successfully"
  exit 1
fi
if ! echo "$cycle_output" | grep -q "dependency cycle: a -> b -> a"; then
  echo "Failed: the cycle error does not name the cycle"
  echo "$cycle_output"
  exit 1
fi

echo "Test passed"
