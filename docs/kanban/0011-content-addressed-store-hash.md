# 0011 - Content-addressed store paths

Status: In progress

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

- [ ] Changing an input file's content changes the store path
- [ ] Identical inputs and recipe produce the same store path across
      machines
- [ ] README's hash paragraph updated to match
