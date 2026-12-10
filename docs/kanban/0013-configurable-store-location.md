# 0013 - Configurable and persistent store location

Status: Done

## Problem

`cli/build.rs` hardcodes `STORE_PATH = "/tmp/ncbuild/"`. The store is
therefore wiped on every reboot (and by any tmp cleaner), so the build
cache is lost between runs. The location also cannot be moved for
multi-user setups, disks with more space, or per-project isolation.

The store path is not part of the recipe hash, so making it
configurable does not threaten the "same recipe, same output path"
guarantee.

## Goal

The store root is configurable and defaults to somewhere persistent;
outputs survive reboots by default.

## Proposed approach

- Read the store root from an env var (e.g. `NCBUILD_STORE`) and/or a
  `--store` flag, falling back to a persistent default (e.g. under
  `$XDG_CACHE_HOME/ncbuild`).
- Keep the store root out of the recipe hash, like `runner`.
- Update the README store-path paragraph.

## Open questions

- Precedence between env var and flag.
- Default location: XDG cache, or per-project (e.g. `.ncbuild/store/`)?
- Migration story for existing `/tmp/ncbuild` outputs: none needed if
  0011 lands first (content-addressed paths rebuilt on demand).

## Acceptance

- [x] Store location overridable without code changes
- [x] Default location survives a reboot
- [x] README documents the store location and its override

## Result

`Store::resolve` picks the store root with the usual CLI precedence:
`--store` wins over `NCBUILD_STORE`, which wins over the default. Empty
values are treated as unset, like the runner env vars. `ncbuild build`
logs the resolved root.

Decisions on the open questions:

- Precedence: flag over env var, following the clap convention that an
  explicit command-line value overrides the environment.
- Default: `$XDG_CACHE_HOME/ncbuild`, falling back to
  `$HOME/.cache/ncbuild` when `XDG_CACHE_HOME` is unset. Chosen over a
  per-project store (e.g. `.ncbuild/store/`): a per-project store would
  re-download images per project and clutter repositories, while the
  XDG cache is persistent across reboots and shared across projects.
  With neither override nor `HOME` set, resolution fails with a hint to
  set `--store` or `NCBUILD_STORE`.
- Migration: none. Old `/tmp/ncbuild` outputs are simply rebuilt into
  the new root on demand; the `$hash-$name` suffix is unchanged, so
  existing content-addressed outputs keep the same name under any root.

The store root stays out of the recipe hash by construction (it is not
a recipe field, like `runner`), so the same recipe builds the same
`$hash-$name` path under whichever root is configured. README gained a
"Store" section documenting the root, its precedence and `--store`.

Review hardening: empty values fall through to the next source; a
relative `XDG_CACHE_HOME` is ignored (the XDG spec requires an absolute
value), while a relative `--store`/`NCBUILD_STORE` path is accepted
as-is; `NCBUILD_STORE` is decoded only when the flag loses, so a
non-UTF-8 value cannot poison a valid `--store`; and the store root is
created and probed for writability (a scratch entry is created and
removed) before any image is pulled — `create_dir_all` alone accepts
an existing mode-555 root. The integration test builds into a
`mktemp -d` store (cleaned up on exit) to stay hermetic.
