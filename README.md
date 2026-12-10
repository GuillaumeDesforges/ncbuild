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
(`/tmp/ncbuild/$hash-$name`): `$hash` covers the recipe fields and the
contents of every input (files and directories are hashed
recursively, ignoring modification times and permissions), so the
same recipe built from the same input contents always lands on the
same store path on any machine, and editing an input without touching
the recipe produces a new path. Symlinks inside inputs are hashed as
their target path, like Nix's NAR format — not as the content they
point to, so data read through a symlink should be a direct input.
ncbuild copies the directory out of
the container to that same path and prints it on success. Rebuilding
a recipe whose store path already exists overwrites it, so the path
always holds the latest build's output.

Then run in the same folder:

```bash
ncbuild build
```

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
