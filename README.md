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
(`/tmp/ncbuild/$hash-$name`, a hash of the recipe fields — not of the
input or output contents); ncbuild copies the directory out of the
container to that same path and prints it on success.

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
with a clear error naming it.

## Roadmap

Upcoming work is planned on the kanban board, one issue file per
change: see [`docs/kanban/0000-index.md`](docs/kanban/0000-index.md).
