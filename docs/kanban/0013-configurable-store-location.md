# 0013 - Configurable and persistent store location

Status: In progress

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

- [ ] Store location overridable without code changes
- [ ] Default location survives a reboot
- [ ] README documents the store location and its override
