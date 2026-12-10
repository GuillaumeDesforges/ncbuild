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
fail_dir="$(mktemp -d)"
parallel_dir="$(mktemp -d)"
trap 'rm -rf "$store_dir" "$cycle_dir" "$fail_dir" "$parallel_dir"' EXIT

# First build: three recipes, hello and bye concurrently, world after
# hello reads its output through the container store.
# set -e would exit on a failed build before the exit code is checked.
set +e
build_output="$(ncbuild build --store "$store_dir" 2>"$store_dir/logs.txt")"
build_exit_code=$?
set -e

if [ $build_exit_code -ne 0 ]; then
  echo "Build failed"
  cat "$store_dir/logs.txt"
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

# A failing recipe fails the whole build with the recipe named, the
# exit status reported, and the build's own stderr shown. Its consumer
# never runs, while an unrelated recipe finishes anyway, and no
# container of the failed build is left behind.
cat > "$fail_dir/ncbuild.json" <<'EOF'
[
  {
    "name": "boom",
    "build_docker_image": "bitnami/minideb",
    "runner": "docker",
    "executable": "/bin/sh",
    "args": ["-c", "echo 'boom went bust' >&2 && exit 7"]
  },
  {
    "name": "consumer",
    "build_docker_image": "bitnami/minideb",
    "runner": "docker",
    "depends_on": ["boom"],
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out"]
  },
  {
    "name": "sleeper",
    "build_docker_image": "bitnami/minideb",
    "runner": "docker",
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out && sleep 3 && echo done > $out/done.txt"]
  }
]
EOF
cd "$fail_dir"
set +e
fail_output="$(ncbuild build --store "$store_dir" 2>&1)"
fail_exit_code=$?
set -e
if [ "$fail_exit_code" -eq 0 ]; then
  echo "Failed: a project with a failing recipe built successfully"
  exit 1
fi
for expected_error in "recipe boom failed" "container exited with status 7" "boom went bust"; do
  if ! echo "$fail_output" | grep -q "$expected_error"; then
    echo "Failed: the failure output does not contain '$expected_error'"
    echo "$fail_output"
    exit 1
  fi
done
if echo "$fail_output" | grep -q "Building consumer"; then
  echo "Failed: the consumer of a failing recipe was started"
  echo "$fail_output"
  exit 1
fi
# The unrelated sleeper recipe still ran to completion, so the build
# waited for it and cleaned up its container.
sleeper_path="$(echo "$fail_output" | grep -o '/[^ ]*-sleeper' | head -1)"
if [ ! -f "${sleeper_path}/done.txt" ]; then
  echo "Failed: the unrelated sleeper recipe did not complete"
  exit 1
fi
sleeper_hash="$(basename "$sleeper_path")"; sleeper_hash="${sleeper_hash%-sleeper}"
boom_hash="$(echo "$fail_output" | grep -o '/[^ ]*-boom' | head -1)"
boom_hash="$(basename "$boom_hash")"; boom_hash="${boom_hash%-boom}"
for container in "ncbuild-$sleeper_hash" "ncbuild-$boom_hash"; do
  if [ -n "$(docker ps -aq --filter "name=$container")" ]; then
    echo "Failed: container $container was left behind by the failed build"
    exit 1
  fi
done

# Independent recipes build concurrently: two recipes that each sleep
# 3 seconds must finish well under the 6+ seconds of a sequential
# build.
cat > "$parallel_dir/ncbuild.json" <<'EOF'
[
  {
    "name": "slow-1",
    "build_docker_image": "bitnami/minideb",
    "runner": "docker",
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out && sleep 3"]
  },
  {
    "name": "slow-2",
    "build_docker_image": "bitnami/minideb",
    "runner": "docker",
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out && sleep 3"]
  }
]
EOF
cd "$parallel_dir"
parallel_start="$(date +%s%N)"
ncbuild build --store "$store_dir" >/dev/null 2>&1
parallel_end="$(date +%s%N)"
parallel_elapsed=$(( (parallel_end - parallel_start) / 1000000000 ))
if [ "$parallel_elapsed" -ge 5 ]; then
  echo "Failed: two independent 3s recipes took ${parallel_elapsed}s, expected concurrent (under 5s)"
  exit 1
fi

echo "Test passed"
