# ncbuild

Declarative build system based on containers.

## Usage

Write a recipe in `ncbuild.json`.

```json
{
  "name": "hello",
  "build_docker_image": "bitnami/minideb",
  "executable": "/bin/sh",
  "args": ["-c", "mkdir -p $out && echo 'hello world' > $out/hello.txt"]
}
```

- `name`: name of the recipe
- `build_docker_image`: the Docker image to build the output within
- `inputs`: absolute host paths of files or directories the build reads (bind-mounted read-only at the same path inside the container)
- `executable`: name or path to the executable to run the build
- `args`: arguments to pass to the executable
- `runner`: the OCI runner to build with (see below); optional

The build writes its output to the directory given by the `$out`
environment variable. `$out` is already the final store path
(`<store root>/$hash-$name`, a hash of the recipe fields — not of the
input or output contents); ncbuild copies the directory out of the
container to that same path and prints it on success.

Then run in the same folder:

```bash
ncbuild build
```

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
- `podman`: `$XDG_RUNTIME_DIR/podman/podman.sock`
- `unix:///path/to/socket`: an explicit socket, path must be absolute

The runner does not change what the build produces: it is excluded from
the recipe hash, so the same recipe builds the same output path on any
machine. ncbuild checks a configured socket exists before building, so
a missing runner fails fast with a hint, and probes the daemon before
the first image pull.

## Roadmap

Upcoming work is planned on the kanban board, one issue file per
change: see [`docs/kanban/0000-index.md`](docs/kanban/0000-index.md).
