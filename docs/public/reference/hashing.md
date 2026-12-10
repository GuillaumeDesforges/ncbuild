# Hashing and store paths

Every build lands at `<store root>/<build hash>-<recipe name>`. The
build hash is a SHA-256 over three layers, each a hex digest; the same
recipe built from the same input contents always produces the same
path, on any machine, from any checkout, on any daemon.

## Layer 1: the recipe hash

SHA-256 of the canonical JSON serialization of the recipe's
output-defining fields, in declaration order: `name`,
`build_docker_image`, `inputs`, `executable`, `args`, and `depends_on`
(serialized only when non-empty). The `runner` field is excluded — it
does not change what the build produces.

`inputs` is hashed **as written** (relative paths stay relative), so
the recipe hash is independent of the checkout path.

## Layer 2: the input content hash

SHA-256 over the 32-byte digest of each resolved input, in the order
the recipe lists them. A digest is SHA-256 of:

- a regular file: the literal `file`, a NUL, the file length in bytes
  as a 64-bit little-endian integer, then exactly that many bytes of
  content; a file that changes size while being hashed is an error
- a directory: the literal `dir`, a NUL, then for each entry sorted by
  name, the entry name, a NUL, and the entry's 32-byte digest; the
  fixed child length keeps the encoding unambiguous
- a symlink: the literal `link`, a NUL, then the target path as
  written — like Nix's NAR format, symlinks hash as their target, not
  as the content they point to; data read through a symlink should be a
  direct input
- anything else (socket, fifo, device) is an error

Content only: modification times, permissions and ownership are
ignored. Input paths are not in the digest; the recipe hash already
covers the `inputs` list. A missing input fails the hash, before any
image is pulled.

## Layer 3: the dependency fold

The build hash is SHA-256 of the recipe hash, the input content hash,
then each dependency's build hash, in `depends_on` order. A dependency
is covered transitively (its own hash covers its recipe and inputs,
recursively) without reading its output from the store, so the hash is
computable before the dependency has been built and is independent of
the store root. Recipes without dependencies hash exactly as they did
before dependencies existed.

## What is excluded, and why it is stable

- `runner`: a daemon choice does not change what a build produces.
- the store root: it is not a recipe field at all.

Both exclusions are enforced by a dedicated serialization view with a
unit test guarding that every new output-affecting recipe field joins
the hash (see
[hash exclusions](../explanation/hash-exclusions.md)).

## Pinning

The recipe hash, the input-hash encoding and the dependency-less build
hash are each pinned bit for bit by golden unit tests. If the scheme
ever changes, every existing store path changes with it — that is the
point: the tests make such a change impossible by accident.

## Consequences

- Editing an input without touching the recipe produces a new store
  path; the old output stays behind.
- A rebuild that actually runs (see
  [caching](../explanation/caching.md)) overwrites its store path
  wholesale: whatever occupied the path is removed first, so the path
  always holds exactly the latest build's output.
- The container name is `ncbuild-<build hash>`, so two concurrent
  builds of the same recipe from different inputs cannot collide on a
  container name.
