# Graph scheduling

A project is a set of recipes with `depends_on` edges between them.
`ncbuild build` builds the whole graph; this page explains the order,
the concurrency, and the shape of the implementation. The user-visible
rules are in the [recipe format](../reference/recipe-format.md).

## Plan first, connect later

The whole graph is planned as pure host-side work before any daemon is
contacted: parse the file, validate names and dependencies, reject
cycles, topologically sort, resolve inputs, compute every build hash
and output path, and mark cache hits. The payoff is fail-fast behavior:
a broken project — a cycle, an input escaping the project root, a
missing input file — fails before any image is pulled or container
created, instead of failing halfway through an expensive build.

Planning in dependency order also solves the hash chicken-and-egg: a
consumer's build hash folds its dependencies' build hashes, so each
dependency must be planned before its consumers (see
[hashing](../reference/hashing.md)).

## Deterministic order, bounded concurrency

The sort is a depth-first topological walk in file order, so the build
order is deterministic — the same project always plans the same way,
and output paths are printed in that order, dependencies first.

At run time every recipe is a task that first awaits its
dependencies' handles (one shared handle per dependency, so diamond
graphs wait on the same build, not one per consumer), then takes one
permit of a semaphore capped at 4 concurrent containers. Independent
recipes therefore build in parallel, but a large project cannot
overload the daemon: the cap is a constant, chosen to bound daemon
load, not derived from recipe count or CPU count.

Recipes that share a runner share one daemon connection, opened and
probed once per distinct runner before the build starts.

## Why await everything before reporting failure

The tempting implementation returns on the first failed task. It would
also drop the remaining tasks mid-flight — their containers would
keep running with nobody left to remove them. So the scheduler awaits
every task, lets unrelated recipes finish and clean up their
containers, then reports the first error and logs the rest. A failed
build therefore leaves no container behind by construction (see
[failure handling](failure-handling.md)).

## Alternatives considered

- **Per-recipe target selection** (`ncbuild build <recipe>`): rejected
  — the cache makes full builds cheap, since unchanged recipes are
  skipped anyway, and the diff for dependency wiring stays small.
- **Persisted build status**: not needed — the content-addressed
  store *is* the status: a recipe is up to date if and only if its
  output path exists. No marker files, no database, nothing to
  invalidate.
