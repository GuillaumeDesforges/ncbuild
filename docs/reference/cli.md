# CLI

`ncbuild` has one subcommand: `build`.

## `ncbuild build`

Build the project in the current directory. Reads `ncbuild.json` (see
[recipe format](recipe-format.md)), builds every recipe of the project
(see [graph scheduling](../explanation/graph-scheduling.md)), and
prints one output path per recipe to stdout, dependencies first.
Progress and diagnostics go to stderr.

Flags:

- `--debug`: log at debug level (the default is info). Debug level adds
  the resolved input paths and mount targets, the image-pull decision,
  and the container IDs.
- `--keep-containers`: keep the build container instead of removing it
  when the build fails, for inspection; ncbuild logs the container ID.
  See [how to inspect a failed build](../how-to/inspect-a-failed-build.md).
- `--store <dir>`: directory for build outputs. Defaults to
  `NCBUILD_STORE`, then `$XDG_CACHE_HOME/ncbuild`, then
  `$HOME/.cache/ncbuild` (see [store](store.md)).

`ncbuild` exits 0 on success and 1 on failure (see
[error behavior](errors.md)).

Container names are deterministic (`ncbuild-<build hash>`), so the
next build of the same recipe removes a leftover container before
creating its own; a still-running one is another build of the same
recipe, and that build fails with an error naming it instead of
killing the container (see
[error behavior](errors.md#container-name-collisions)).

## `ncbuild help`, `--help`

Standard clap-generated help; `ncbuild build --help` lists the flags.
