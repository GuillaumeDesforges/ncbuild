# Store

Build outputs live under a store root, one directory per recipe:
`<store root>/<build hash>-<name>`.

## Root resolution

In order of precedence:

1. `--store` on the command line
2. the `NCBUILD_STORE` environment variable
3. the default: `$XDG_CACHE_HOME/ncbuild`, or `$HOME/.cache/ncbuild`
   when `XDG_CACHE_HOME` is not set

Semantics:

- An empty `--store` or `NCBUILD_STORE` value is treated as unset.
- A relative `--store` or `NCBUILD_STORE` path is used as-is, relative
  to the current directory.
- A relative `XDG_CACHE_HOME` is ignored (the XDG spec requires an
  absolute value) and the `HOME` fallback applies.
- With neither an override nor `HOME` set, resolution fails with a hint
  to set `--store` or `NCBUILD_STORE`.
- A non-UTF-8 `NCBUILD_STORE` is an error unless `--store` wins over
  it.

The resolved root is logged on every build (`Store path: ...`).

## Writability

Before any image is pulled, the root is created if missing and probed
by creating and removing a scratch entry (`.ncbuild-write-probe`) in
it. An unwritable root fails the build up front rather than after the
work has run.

## Invariance

The store root does not change what a build produces: it is not part
of the build hash, so the same recipe builds the same `<hash>-<name>`
path under whichever root is configured. The default lives in the
user's cache directory, so outputs survive a reboot and are shared
across projects.

## Output directories

A cache hit leaves the existing directory untouched. A build that
runs removes whatever occupies its store path first (a previous output
directory, or a stray file at the same path) and extracts the fresh
output there, so the path always holds the latest build's result. See
[caching](../explanation/caching.md) for the skip rule and its
caveats.
