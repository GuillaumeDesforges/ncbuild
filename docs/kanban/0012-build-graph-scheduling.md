# 0012 - Schedule the build graph

Status: Done

## Problem

From the README TODO: "schedule build graph".

A project is currently a single recipe: `cli/build.rs` loads one
`ncbuild.json` and builds it. Recipes cannot depend on other recipes, and
there is no way to build several targets or run independent builds in
parallel. `Store` and the content-addressed output paths
(`hash-name`) already look like the pieces of a build graph, but
nothing schedules them.

## Goal

A project can declare multiple recipes with dependencies between them,
and `ncbuild build` schedules the graph: correct topological order,
independent recipes built in parallel, each recipe's inputs pulled from
the store outputs of its dependencies.

## Proposed approach

- Extend the recipe format to declare dependencies, e.g. a recipe field
  `"inputs": [{"recipe": "hello"}]` or a project-level `ncbuild.json`
  holding a list of recipes.
- Topologically sort recipes; detect and reject cycles with a clear
  error naming the cycle.
- Schedule with a bounded worker pool (tokio tasks + semaphore), so the
  number of concurrent containers is capped.
- Wire dependency outputs into consumer builds via the store (depends on
  0002 for how inputs reach the container).
- A recipe whose output is already in the store with a matching hash is
  skipped (the hash-based cache already gives the keying).

## Open questions

- Single file with all recipes, or one file per recipe plus a manifest?
- CLI target selection (`ncbuild build hello`) and transitive rebuild?
- Persist build status across runs?

## Acceptance

- [x] Recipes can depend on other recipes
- [x] Dependency order is respected; cycles are rejected
- [x] Independent recipes run concurrently (bounded)
- [x] Unchanged recipes are not rebuilt (cache hit by hash)

## Result

Implemented as one vertical slice: multi-recipe projects, graph
scheduling with bounded parallelism, cache-hit skips, and the
container-name collision fix.

Decisions on the open questions:

- **Recipe format**: `ncbuild.json` stays the single project file and
  stays backward compatible. It parses untagged as either one recipe
  (a JSON object, exactly the historical format and hash) or a list
  of recipes (a JSON array). Each recipe gains an optional
  `depends_on: [names]` field. No `recipes/` directory or manifest:
  one file is simpler and the array reads well in the README example.
- **Dependency wiring**: a dependency's store output is bind-mounted
  read-only at `/ncbuild/store/<dependency recipe name>` inside the
  consumer's container — the flat-name scheme of 0009, keyed by recipe
  name so consumers never need the content-addressed path. A declared
  input with the same name as a dependency is rejected with an error
  naming both.
- **Hashing**: the consumer's build hash is
  `Store::build_hash_with_dependencies`: the existing recipe hash +
  input contents hash, plus each dependency's build hash folded in,
  in `depends_on` order. This covers a dependency transitively (its
  hash covers its recipe and inputs, recursively) without reading the
  dependency's output from the store, so the hash stays independent of
  the store root and computable before the dependency has been built.
  Recipes without dependencies hash exactly as before the build graph
  (pinned by a golden test in `store.rs` and verified live: the hello
  example and a failing recipe produce the same store paths on the
  base commit and on this one). `depends_on` itself is part of the
  recipe hash, serialized only when non-empty so existing hashes do
  not change.
- **CLI target selection**: `ncbuild build` builds every recipe of
  the project, in dependency order, and prints one output path per
  line (dependencies first). No per-recipe target selection: the diff
  stays small and the cache makes full builds cheap. Rebuilds of a
  changed dependency are transitively automatic through the folded
  hashes (its consumers get new store paths).
- **Persisted build status**: not needed — the content-addressed
  store *is* the status. A recipe is up to date iff its output path
  exists; no marker files or status database.
- **Scheduling**: DFS topological sort (deterministic, file order),
  cycle rejected with the cycle named (`dependency cycle: a -> b -> a`);
  the plan (hashes, output paths, up-to-date flags) is computed
  host-side before connecting to any daemon, so cycles and broken
  recipes fail before an image pull. Builds run as tokio tasks, each
  awaiting shared handles of its dependencies, with a `Semaphore`
  capping concurrency at 4 containers. Recipes with different
  `runner` values get one connection per distinct runner.
- **Cache hit**: skip by default (no flag). If the output path
  exists, ncbuild logs `Recipe <name> is up to date at <path>` and
  prints the path without running a container. Consequence for 0011's
  "rebuild overwrites the store path": a same-hash rebuild no longer
  reruns, so files planted manually inside a skipped output directory
  are left as they are; the builder's remove-then-extract logic stays
  as defense for builds that do run. `tests/build_hello.sh` was
  updated accordingly (it asserted stale-file removal on a same-hash
  rebuild, which is now a cache-hit skip).
- **Container name collision** (the CI-breaking 409): before creating
  a container, ncbuild force-removes any existing container with the
  deterministic name `ncbuild-<build hash>` — it is ncbuild's own
  namespaced name, so a leftover is from a crashed or
  `--keep-containers` run (or a concurrent build of the same recipe).
  `--keep-containers` semantics are preserved: the failed build's
  container is kept for inspection until the next build of the same
  recipe removes it. Verified live by planting a stale container with
  the exact name and rebuilding successfully.

Known limitation, accepted for simplicity: the up-to-date check is
`output path exists`. A store path left partial by a crash mid-extract
would be skipped instead of rebuilt; deleting the path forces a
rebuild. Atomic temp-dir-then-rename extraction would close this and
remains future work.

Tests: unit tests for toposort/cycle naming, project validation
(unique/usable names, unknown and duplicate dependencies), planning
(order, dep wiring, cache-hit flag, transitive hash change), mounts
(dependency mounts and input collision) and hash folding
(`store.rs`); `tests/build_hello.sh` (single recipe, cache-hit skip)
and the new `tests/build_graph.sh` (3-recipe graph built concurrently
with a dependency reading its dependency's output, cache-hit skips,
cycle rejection) both pass against live Docker.
