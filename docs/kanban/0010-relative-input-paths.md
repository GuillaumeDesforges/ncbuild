# 0010 - Relative input paths

Status: In progress

Related: 0009 (mount target), 0011 (inputs must be content-hashable
wherever they live).

## Problem

The README documents `inputs` as "absolute host paths", and `builder.rs`
mounts `target = source = input`. Recipes are therefore tied to the
host's directory layout: the same project checked out at a different
path needs a different recipe. Issue 0009 fixes the container-side
path (`/ncbuild/store/`), but nothing lets the recipe itself stop
referencing host-absolute paths.

## Goal

A recipe can declare inputs relative to the project (the recipe file's
directory), so the same recipe works wherever the project is checked
out.

## Proposed approach

- In recipe loading, resolve relative `inputs` against the recipe
  file's directory; keep absolute paths working as-is.
- Update `examples/hello/ncbuild.json` and the README `inputs` bullet.
- Decide once 0009 lands: how relative inputs are named under
  `/ncbuild/store/` (flat name vs mirrored relative path).

## Open questions

- Reject `..` escaping the project root, or allow it?
- Do relative paths participate in the hash as written, or as resolved
  absolute paths? (Resolved would break the "same recipe anywhere"
  goal; as-written is the likely answer, to be confirmed with 0011.)

## Acceptance

- [ ] A recipe with relative inputs builds identically from two
      different checkout paths
- [ ] README documents relative inputs
