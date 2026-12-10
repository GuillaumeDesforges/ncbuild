# Explanation

The why behind ncbuild's design: content addressing, the fixed
container layout, hash exclusions, the graph scheduler, caching and
failure handling. No steps here — the [how-to guides](../how-to/index.md)
cover tasks and the [reference](../reference/index.md) covers the
facts.

- [The content-addressed store](content-addressed-store.md) — why the
  store path is derived from the recipe and inputs, and the Nix
  lineage.
- [The fixed container layout](fixed-container-layout.md) — why inputs
  mount under `/ncbuild/store/<name>`.
- [Hash exclusions](hash-exclusions.md) — why the runner and the store
  root cannot change a store path.
- [Graph scheduling](graph-scheduling.md) — toposort, bounded
  concurrency, planning before connecting.
- [Caching](caching.md) — the cache-hit skip and its tradeoffs.
- [Failure handling](failure-handling.md) — failure propagation and
  the container lifecycle.
