# How to change the store location

Where ncbuild writes build outputs (`<store root>/<hash>-<name>`).
The precedence rules and edge cases live in the
[store reference](../reference/store.md); this page is the procedure.

## For one build: `--store`

```bash
ncbuild build --store /mnt/big-disk/ncbuild
```

## For a shell: `NCBUILD_STORE`

```bash
export NCBUILD_STORE=/mnt/big-disk/ncbuild
ncbuild build
```

## Permanently: `XDG_CACHE_HOME`

The default store root lives under `$XDG_CACHE_HOME/ncbuild` (or the
`HOME` fallback); set `XDG_CACHE_HOME` in your environment to move
everything cached. The exact default and its edge cases (the value
must be absolute) live in the
[store reference](../reference/store.md).

## Check what was picked

ncbuild logs the resolved root on every build:

```console
[... INFO  ncbuild::cli::build] Store path: /home/you/.cache/ncbuild
```

The root is created if missing and probed for writability before
anything is pulled. Outputs are addressed by content, not by root, so
switching roots does not change what builds produce — the same recipe
lands on the same `<hash>-<name>` directory under whichever root is
active.
