# ncbuild

Declarative build system based on containers.

## Usage

Write a recipe in `ncbuild.json`.

```json
{
  "name": "hello",
  "build_docker_image": "bitnami/minideb",
  "inputs": ["input/greeting.txt"],
  "executable": "/bin/sh",
  "args": ["-c", "mkdir -p $out && cp /ncbuild/store/greeting.txt $out/hello.txt"]
}
```

- `name`: name of the recipe
- `build_docker_image`: the Docker image to build the output within
- `inputs`: host paths of files or directories the build reads; relative paths resolve against the recipe file's directory (the project root) and must not escape it via `..` (each input is bind-mounted read-only under `/ncbuild/store/` inside the container, see below). Containment is lexical: a symlink inside the project pointing outside is followed at mount time, and its target content is not covered by the input hash. `~` is not expanded.
- `executable`: name or path to the executable to run the build
- `args`: arguments to pass to the executable
- `runner`: the OCI runner to build with (see below); optional

Inside the build container the layout is fixed: the output directory
is given by the `$out` environment variable and each input is
bind-mounted read-only at `/ncbuild/store/<name>`, where `<name>` is
the input's own file or directory name — `/home/me/data/frames`
appears at `/ncbuild/store/frames`. Recipes therefore do not depend on
the host directory layout. Relative inputs resolve against the recipe
file's directory: `input/greeting.txt` in a project checked out at
`/home/me/app` reads `/home/me/app/input/greeting.txt`. The recipe
hash covers relative inputs as written, so the same recipe builds the
same store path wherever the project is checked out; the input hash
covers the resolved contents. `$out` is already the final store path
(`<store root>/$hash-$name`): `$hash` covers the recipe fields and the
contents of every input (files and directories are hashed
recursively, ignoring modification times and permissions), so the
same recipe built from the same input contents always lands on the
same store path on any machine, and editing an input without touching
the recipe produces a new path. Symlinks inside inputs are hashed as
their target path, like Nix's NAR format — not as the content they
point to, so data read through a symlink should be a direct input.
ncbuild copies the directory out of the container to that same path
and prints it on success. Rebuilding a recipe whose store path already
exists overwrites it, so the path always holds the latest build's
output.

Then run in the same folder:

```bash
ncbuild build
```

## CLI

`ncbuild build` accepts the following flags:

- `--debug`: log at debug level (default info)
- `--keep-containers`: keep the build container instead of removing it when the build fails, for inspection (ncbuild logs the container ID)
- `--store`: directory for build outputs, see the Store section below

## Store

Build outputs live under a store root, one directory per recipe
(`$hash-$name`). The root is, in order of precedence:

- `--store` on the command line
- the `NCBUILD_STORE` environment variable
- the default: `$XDG_CACHE_HOME/ncbuild`, or `$HOME/.cache/ncbuild`
  when `XDG_CACHE_HOME` is not set

```bash
ncbuild build --store /mnt/big-disk/ncbuild
```

An empty `--store` or `NCBUILD_STORE` value is treated as unset. A
relative `--store` or `NCBUILD_STORE` path is used as-is, relative to
the current directory; a relative `XDG_CACHE_HOME` is ignored (the XDG
spec requires an absolute value) and the `$HOME` fallback applies.

The default lives in the user's cache directory, so outputs survive a
reboot. The store root does not change what a build produces: it is
not part of the recipe hash, so the same recipe builds the same
`$hash-$name` path under whichever root is configured. ncbuild checks
the store root is writable — by creating and removing a scratch entry
in it — before pulling anything.

## Runners

By default ncbuild connects like the Docker CLI: it honors
`DOCKER_HOST`, else the local Docker socket. Set `runner` in the recipe
to pick a different OCI daemon:

```json
{
  "runner": "orbstack"
}
```

- `docker`: the default connection (`DOCKER_HOST` or the local Docker socket)
- `orbstack`: `$HOME/.orbstack/run/docker.sock`
- `colima`: `$HOME/.colima/default/docker.sock` (the `default` profile)
- `colima:<profile>`: `$HOME/.colima/<profile>/docker.sock`, e.g.
  `"runner": "colima:work"` for a profile started with `colima start -p work`
- `podman`: `$XDG_RUNTIME_DIR/podman/podman.sock`
- `unix:///path/to/socket`: an explicit socket, path must be absolute
- `tcp://host:port`: a remote daemon over plain HTTP, port must be
  explicit (like Docker's `2375` endpoints; no TLS); IPv6 hosts must
  be bracketed, e.g. `tcp://[::1]:2375`

`ssh://` is not supported yet: expose the remote daemon over `tcp://`
instead, e.g. with an SSH tunnel
(`ssh -L 2375:/var/run/docker.sock user@host`, then
`"runner": "tcp://127.0.0.1:2375"`).

Warning: a `tcp://` endpoint is unauthenticated plaintext. Anyone who
can reach it gets root-equivalent access to the daemon, including
bind-mounts of host paths. Use it only on trusted or loopback
networks; on untrusted networks, prefer the SSH tunnel above.

The runner does not change what the build produces: it is excluded from
the recipe hash, so the same recipe builds the same output path on any
machine. ncbuild validates the runner form before building and probes
the daemon before the first image pull, so a dead endpoint fails fast
with a clear error naming it — for a missing Colima profile the error
names the profile and the `colima start -p` command to start it.

## Roadmap

Upcoming work is planned on the kanban board, one issue file per
change: see [`docs/kanban/0000-index.md`](docs/kanban/0000-index.md).
