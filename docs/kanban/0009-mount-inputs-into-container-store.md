# 0009 - Mount or copy inputs into the container store

Status: Done

## Problem

From the README TODO: "mount or copy inputs to container `/ncbuild/store/`".

Today `builder.rs` bind-mounts each input at its own source path
(`target = source = input`), so the build sees inputs at their
host-absolute paths. This ties recipes to the host layout, leaks the
project's directory structure into the container, and will break once
inputs come from the store (outputs of other recipes) rather than the
working directory.

## Goal

Inputs are available to the build under a fixed, predictable container
path — `/ncbuild/store/` — regardless of where they live on the host.

## Proposed approach

- Mount each input under `/ncbuild/store/<name>` instead of its host path
  (decide the naming scheme for inputs that are store paths versus local
  files/directories).
- Update `examples/hello/ncbuild.json` and the README recipe example to
  document the new layout.
- Keep inputs read-only.
- Consider a `--debug`/env escape hatch to inspect the mounted layout for
  debugging (already exists via `--keep-containers`).

## Open questions

- Mount (bind) or copy inputs into the container? Mounts are cheaper;
    copying is more hermetic.
- Flat names or mirror the relative path under the store?

## Acceptance

- [x] A recipe referencing an input finds it under `/ncbuild/store/`
- [x] Inputs are read-only in the container
- [x] README updated; example inputs deferred to issue 0010 (relative
      input paths: a committed example cannot carry a portable
      absolute path)

## Result

Inputs are bind-mounted (mount, not copy: cheaper, and read-only gives
the same protection) at `/ncbuild/store/<name>`, where `<name>` is the
input's flat file or directory name — the naming scheme the open
questions asked about. Store-path inputs arriving from issues
0011/0012 will keep this flat-name scheme. Inputs listed twice are
mounted once; two different inputs with the same name are rejected up
front with a clear error naming both paths, and inputs without a file
name (empty paths, `/`) are rejected before the image pull. Recipes
without inputs are unaffected.

Verified with the real Docker daemon: a recipe reading both a file and
a directory input from `/ncbuild/store/` builds, its output contains
the input contents, a write into a mounted input fails with
"Read-only file system" (only the per-input mounts are read-only, not
the store directory itself), and the host paths are no longer visible
inside the container.

The README recipe example shows the new layout. `examples/hello` was
left without inputs on purpose: inputs must be absolute today (issue
0010 adds relative paths), and a committed example cannot carry a
portable absolute path.
