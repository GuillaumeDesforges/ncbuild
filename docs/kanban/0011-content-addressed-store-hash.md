# 0011 - Content-addressed store paths

Status: Done

Blocks: 0012 (the "cache hit by hash" acceptance criterion)

## Problem

From the README: `$out` is "the final store path (`/tmp/ncbuild/$hash-$name`,
a hash of the recipe fields — not of the input or output contents)".

The store path is keyed on a hash of the recipe JSON fields only.
Editing an input file without touching the recipe leaves the hash
unchanged, so ncbuild reuses the same store path and cannot tell a
fresh output from a stale one. Issue 0012's planned cache ("a recipe
whose output is already in the store with a matching hash is skipped")
inherits this flaw: it would skip rebuilds of targets whose inputs
changed content.

## Goal

Store paths are content-addressed: the same input contents plus the
same recipe always yield the same store path, and any content change
yields a different one, so stale outputs are never reused.

## Proposed approach

- Hash the contents of each input (file or directory) before building
  and fold that into the store-path hash, alongside the recipe fields.
- This breaks the "build straight into the final $out" simplification:
  inputs can be hashed upfront but the output cannot, so the build
  should write to a temporary path that ncbuild then copies to (or
  replaces with) the final content-addressed path.
- Keep `runner` excluded from the hash (the guarantee from 0008).

## Open questions

- Directory hashing scheme: sorted entries, content-only (no mtimes,
  no permissions)?
- Should the output content be hashed too (detects nondeterministic
  builds), or is the input-side hash sufficient?
- What happens on a hash collision at the same store path: skip,
  overwrite, or fail loudly?

## Acceptance

- [x] Changing an input file's content changes the store path
- [x] Identical inputs and recipe produce the same store path across
      machines
- [x] README's hash paragraph updated to match

## Result

Store paths are now content-addressed. A new module
`src/builder/input_hash.rs` hashes the inputs before the build;
`Store::build_hash` folds that digest together with the recipe hash
into the store-path hash. The build flow is otherwise unchanged.

Decisions on the open questions:

- **Input hashing scheme** (`input_hash::hash`, doc comment pins it,
  golden test `encoding_is_pinned` fixes the format): one SHA-256
  over the 32-byte path digest of each input, in recipe order. A
  file's digest is a `file` literal, its byte length as 64-bit
  little-endian, then exactly that many bytes — a file that changes
  size while being hashed is an error. A directory's digest is a
  `dir` literal then each entry sorted by name, each entry followed
  by the entry's 32-byte digest: the fixed child length makes the
  encoding unambiguous (a first review found that an unframed
  directory encoding let a parent's entries be re-read as a nested
  directory's, hashing different trees identically; the regression
  test `directory_entries_cannot_be_reattached_to_a_parent` fails
  against that old encoding). Content-only: mtimes, permissions and
  ownership are ignored, so identical contents hash identically on
  any machine (unit-tested). Symlinks hash as their target path,
  Nix-NAR-style — the pointed-to content is not read, which also
  makes cycles harmless; sockets, fifos and devices fail loudly.
  Input paths are not in the digest — they are already covered by
  the recipe hash, which includes the `inputs` list.
- **Where the fold happens**: `Recipe::hash()` is untouched — the
  pinned hash test (`hash_is_stable`) still passes bit for bit, and
  the `RecipeHashView` mechanism is unchanged. Input-content hashing
  happens at build time in `Store::build_hash`, which is
  `sha256(recipe_hash || input_hash)` over the two fixed-length hex
  digests. `Store::output_path` now takes that precomputed build hash,
  so inputs are read exactly once, before the build. The container
  name uses the build hash too, so concurrent builds of the same
  recipe with different input contents cannot collide on a container
  name.
- **Temp path proposal: rejected.** The issue assumed the output
  content had to be part of the store path, forcing a two-phase
  build. It does not: the path addresses the inputs plus recipe,
  which are fully known before the build, so building straight into
  `$out` in the container and copying out afterwards (the existing
  flow) stays correct. A temp-then-rename would only be needed to
  make extraction atomic, which the overwrite rule below makes
  unnecessary.
- **Output hashing: not done.** The input-side hash is sufficient
  for the goal (stale outputs are never reused); hashing the output
  to detect nondeterministic builds is a separate concern, left off
  the board for now.
- **Same store path on rebuild: overwrite, wholesale.** The same path
  now implies the same recipe and input contents, so a rebuild
  removes whatever occupies the path before extracting — an existing
  output directory, or a stray regular file that would otherwise
  make the extraction fail confusingly — and the path always holds
  exactly the latest build's output. `tests/build_hello.sh` enforces
  this: it rebuilds the same recipe with a stale file planted in the
  store path and checks the file is gone and the output content
  intact. A genuine SHA-256 collision between distinct builds is
  cryptographically negligible and not handled. Skipping existing
  paths is deliberately left to issue 0012's cache.

`runner` remains excluded from both digests (unit test
`runner_does_not_change_build_hash`). README's store-path paragraph
now describes the content-addressed hash, the symlink rule and the
overwrite behavior.
