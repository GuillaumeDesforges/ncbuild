# Container layout

Inside a build container, ncbuild fixes the layout: the recipe's
command never sees host paths.

## `$out`

The environment variable `out` is set to the recipe's final store path
(`<store root>/<build hash>-<name>`; see [hashing](hashing.md) and
[store](store.md)). The command writes its output there. After the
container exits 0, ncbuild downloads that directory from the container
and extracts it at the same path on the host — `$out` is already the
final location, not a staging path.

## `/ncbuild/store/`

Each input is bind-mounted **read-only** at
`/ncbuild/store/<flat name>`, where the flat name is the input's own
file or directory name: `/home/me/data/frames` appears at
`/ncbuild/store/frames`, `input/greeting.txt` at
`/ncbuild/store/greeting.txt`. Trailing slashes are stripped. Recipes
therefore do not depend on the host directory layout.

## Dependency mounts

Each dependency's store output is bind-mounted read-only at
`/ncbuild/store/<dependency's recipe name>` — the same flat-name
scheme, keyed by the recipe name, so consumers never need to know the
content-addressed path.

An input and a dependency colliding on one target are rejected with an
error naming both.

## Command, logs, exit

The container command is `[executable, args...]`. After the container
exits, its full stdout and stderr are printed whether the exit status
is zero or not; a nonzero status fails the build with the status
reported (see [error behavior](errors.md)).
