# 0010 - Relative input paths

Status: Done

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

- [x] A recipe with relative inputs builds identically from two
      different checkout paths
- [x] README documents relative inputs

## Result

Recipes can declare `inputs` relative to the project. `Recipe::resolve_inputs`
(`src/builder/recipe.rs`) resolves them against the project root — the
recipe file's directory — lexically, without consulting the
filesystem, so the result depends only on the recipe as written.
Absolute inputs are returned unchanged. `Builder::build` now takes the
project root, resolves the inputs before anything else (so an
escaping input fails fast, before the image pull, like 0009's mount
validation), and passes the resolved paths to `Store::build_hash` and
`input_mounts`; the recipe itself still hashes its inputs as written.

Decisions on the open questions:

- **Hash: as written, confirmed.** `Recipe::hash` is untouched (the
  pinned `hash_is_stable` test still passes bit for bit): the recipe
  hash covers `inputs` as written, and the input hash (0011) covers
  the resolved contents — it is content-only, paths are not in the
  digest. The same recipe plus the same contents therefore yields the
  same store path from any checkout path (unit test
  `build_hash_is_independent_of_the_checkout_path`, which also checks
  the converse: changing one checkout's input content moves the path).
  `tests/build_hello.sh` exercises it live: it copies `examples/hello`
  to a second temporary checkout and asserts the same store path.
- **`..`: rejected when it escapes.** A relative input popping past
  the project root fails with "input ... escapes the project root:
  relative inputs resolve against the recipe's directory and must stay
  under it" (unit-tested for `../x` and `a/../../x`; verified live
  against Docker). Lexically interior `..` that stays inside the root
  (`input/../src`) resolves normally, since it never escapes.
- **The root itself is not an input.** A relative input that resolves
  to the project root exactly (`""`, `"."`) is rejected: mounting the
  whole project would silently expose files the recipe does not name.
- **Container-side naming: unchanged flat name**, as landed in 0009.
  A relative input mounts at `/ncbuild/store/<file name>` like any
  other input, so nothing here depends on the checkout path either.

`Store::build_hash(recipe, inputs)` now takes the resolved inputs
explicitly; its doc comment pins that the recipe hash covers the
inputs as written and the input hash covers the resolved contents.
`examples/hello` gained a real relative input (`input/greeting.txt`,
read from `/ncbuild/store/greeting.txt` by the build, copied into
`$out/hello.txt`), and the integration test still asserts the output
content. README documents relative inputs in the recipe example, the
`inputs` bullet and the store-path paragraph.
