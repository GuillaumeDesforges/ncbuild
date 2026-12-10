# The content-addressed store

ncbuild derives a recipe's output location from the recipe and the
contents of its inputs, before anything is built: the store path is
`<store root>/<build hash>-<name>`, where the build hash covers the
recipe fields, every input's contents, and every dependency's build
hash (the scheme is specified in
[hashing](../reference/hashing.md)). This is the design ncbuild owes
the most to Nix, and the one that most shapes how it behaves.

## The Nix lineage

Nix popularized the idea that a build's identity is its inputs: a
store path computed from what goes *in*, not from what comes *out*.
ncbuild borrows three consequences of that idea:

- **Reproducibility of location.** The same recipe and the same input
  contents land on the same path on any machine, from any checkout.
  Store paths can be compared, shared, and trusted to hold one
  specific thing — a path is never "whatever the last build of this
  name happened to produce".
- **The store is the build status.** Nothing records whether a recipe
  was built: an existing path *is* the completed build, which is the
  entire cache mechanism (see [caching](caching.md)). No marker files,
  no database to invalidate, nothing to get out of sync.
- **The NAR symlink rule.** The input hash encodes a symlink as its
  target path, like Nix's NAR archive format, rather than following
  it. This keeps hashing stable (a cycle is hashed, not infinitely
  recursed) but it also means the hash does not cover data reached
  *through* a symlink — which is why ncbuild insists such data be
  declared as a direct input.

ncbuild is not Nix: it does not isolate builds from the network or
the system clock, so it does not promise bit-reproducible *outputs*.
What content addressing buys here is a *trustworthy location*: the
path pins the inputs, not the output bytes.

## Why hash the inputs, not the output

Hashing the output would force a two-phase build: run everything,
hash the result, then move it into place. The input-side hash is
known before the build starts, so ncbuild can decide the final path
up front, run the build straight into it (`$out` in the container is
the final store path), and skip work before any container exists.
The tradeoff is that two builds with identical inputs are assumed
identical — a nondeterministic build is never detected, because its
output is never compared to anything.

## Why a rebuild overwrites wholesale

Since the same path implies the same recipe and inputs, a rebuild
that runs cannot be preserving anything of value at that path — so it
removes whatever occupies the path before extracting the fresh
output. Stale files from an older output layout cannot survive. The
one wrinkle is the cache skip: a *skipped* recipe's directory is
untouched, so files planted in it manually stay there (see
[caching](caching.md)).

## Alternatives considered

- **A per-project store** (`.ncbuild/store/` in the repository): it
  would re-download images per project and clutter repositories; the
  XDG cache default is persistent across reboots and shared across
  projects.
- **Output hashing to detect nondeterminism**: rejected as a separate
  concern; the input hash is sufficient for the goal (stale outputs
  are never silently reused).
- **A temp-then-rename extraction** for atomicity: unnecessary once
  the remove-then-extract rule holds — though it is the fix for the
  known partial-output caveat (see [caching](caching.md)).
