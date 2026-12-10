# 0009 - Mount or copy inputs into the container store

Status: In progress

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

- [ ] A recipe referencing an input finds it under `/ncbuild/store/`
- [ ] Inputs are read-only in the container
- [ ] README and examples updated
