# Runners

The `runner` recipe field selects which OCI daemon runs the build.
Omitting it uses the default connection, like the Docker CLI:
`DOCKER_HOST`, else the local Docker socket. `runner` is excluded from
the recipe hash: the same recipe produces the same store path on any
daemon.

One connection is opened per distinct runner value in a project;
recipes sharing a runner share it.

## Forms

| Value | Endpoint |
|-------|----------|
| *(unset)* or `"docker"` | `DOCKER_HOST`, else the local Docker socket |
| `"orbstack"` | `$HOME/.orbstack/run/docker.sock` |
| `"colima"` | `$HOME/.colima/default/docker.sock` (the `default` profile) |
| `"colima:<profile>"` | `$HOME/.colima/<profile>/docker.sock`, e.g. `"colima:work"` for a profile started with `colima start -p work` |
| `"podman"` | `$XDG_RUNTIME_DIR/podman/podman.sock` |
| `"unix:///path/to/socket"` | the explicit socket; the path must be absolute |
| `"tcp://host:port"` | a remote daemon over plain HTTP; the port is mandatory and non-zero, no path suffix; IPv6 hosts must be bracketed, e.g. `tcp://[::1]:2375` |

`ssh://` is not supported yet; build against the remote daemon over
`tcp://` instead, e.g. through an SSH tunnel — see
[how to build on another daemon](../how-to/build-on-another-daemon.md#over-ssh-without-exposing-the-port).

## Validation errors

The runner is validated before any image is pulled:

- `unknown runner <value>`: none of the forms above matched.
- `unix:// runner path must be absolute`: e.g. the classic
  `unix://var/run/docker.sock` typo.
- `tcp://` errors: missing port, port 0, empty host, a port that is not
  a number, a path suffix, an unbracketed IPv6 host.
- A colima profile name must be non-empty with no `/`, and not `.` or
  `..` (it is interpolated into a socket path).
- A missing environment variable needed by a named runner (`HOME` for
  orbstack/colima, `XDG_RUNTIME_DIR` for podman) is an error naming it.
- A configured socket must exist and be a unix socket, e.g.
  `colima socket not found at .../docker.sock: is colima running? start
  the 'work' profile with: colima start -p work`.

## Fail-fast probing

Each distinct daemon is probed (an API version negotiation) before the
first image pull, so a present but dead endpoint fails with an error
naming it (`failed to reach <endpoint>: is the daemon running?`) rather
than surfacing as an unrelated image error.

## Unencrypted tcp endpoints

A `tcp://` endpoint is unauthenticated plaintext HTTP. Anyone who can
reach it gets root-equivalent access to the daemon, including
bind-mounts of host paths. Use it only on trusted or loopback
networks; on untrusted networks, prefer the SSH tunnel (see the
how-to above). TLS is not supported.
