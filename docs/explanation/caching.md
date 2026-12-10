# Caching

A recipe whose output path already exists in the store is a cache hit:
ncbuild logs `Recipe <name> is up to date at <path>` and prints the
path, and no container runs. Skipping is the default; forcing a
rebuild means deleting the store path (see
[how to force a rebuild](../how-to/force-a-rebuild.md)).

## Why an existence check is enough

The store path is content-addressed: it is derived from the recipe and
the input contents (see [hashing](../reference/hashing.md)). If the
path exists, a build of exactly this recipe from exactly these inputs
already completed there — rerunning it could only produce the same
inputs-to-path mapping again. The store directory itself is the cache
entry, so there is no separate cache to invalidate and no way for the
cache and the outputs to disagree about what is built.

## The tradeoffs

- **A skipped directory is not rewritten.** Files planted in it
  manually are left exactly as they are; ncbuild only guarantees the
  directory's content when a build actually runs (and then it
  overwrites the path wholesale). This is deliberate: touching the
  directory of a skipped recipe would defeat the point of skipping.
- **Nondeterministic builds are never detected.** The cache trusts
  that identical inputs produce acceptable output; it does not verify
  the output against a previous build. If a recipe is flaky, the
  first successful build wins until its inputs change.
- **Partial outputs are treated as hits — the known caveat.** The
  up-to-date check is "the output path exists". A crash between
  removing the previous output and finishing the extraction leaves a
  partial directory that a later build treats as a cache hit.
  Deleting the path forces the rebuild. A completion marker, or an
  atomic temp-directory-then-rename extraction, would close this; both
  remain future work.

## Why no `--force` flag

A flag would be a second way to say "the cache is wrong". Deleting the
store path says the same thing with the mechanism the cache itself
uses — existence — and it composes with the graph: deleting one
recipe's path rebuilds it, while its consumers keep their paths (the
dependency's build hash, folded into theirs, has not changed) and stay
cache hits unless their own paths are deleted too.
