# How to build on another daemon

ncbuild defaults to the connection the Docker CLI uses (`DOCKER_HOST`,
else the local socket). To build against a different OCI daemon, set
`runner` in the recipe. The complete list of forms and their validation
rules lives in the [runners reference](../reference/runners.md).

## Pick a well-known runner

```json
{ "runner": "orbstack" }
```

Supported names: `docker` (the default connection), `orbstack`,
`colima` (the `default` profile), `podman`. Recipes without a `runner`
field use the default connection.

## Use a non-default colima profile

```json
{ "runner": "colima:work" }
```

This connects to `$HOME/.colima/work/docker.sock`; start the profile
with `colima start -p work`. A stopped or missing profile fails before
any image is pulled, with an error naming the profile and that command.

## Point at an explicit socket

```json
{ "runner": "unix:///run/user/1000/podman/podman.sock" }
```

The path must be absolute (`unix://` followed by a full path).

## Build against a remote daemon

Expose the remote daemon over plain HTTP and point `runner` at it:

```json
{ "runner": "tcp://build.example.com:2375" }
```

The port is mandatory. On the remote host, that usually means a daemon
already listening on 2375. An unreachable endpoint fails fast at the
probe, before the first image pull.

A `tcp://` endpoint is unauthenticated plaintext and gives anyone who
can reach it root-equivalent access to the daemon — read the warning in
the [runners reference](../reference/runners.md#unencrypted-tcp-endpoints)
before using one.

### Over SSH, without exposing the port

`ssh://` runners are not supported. Tunnel the remote socket instead:

```bash
ssh -L 2375:/var/run/docker.sock user@host
```

then build against the loopback forward:

```json
{ "runner": "tcp://127.0.0.1:2375" }
```

## What to know

- One connection is opened per distinct runner in the project; recipes
  sharing a runner share the daemon connection.
- The runner never changes build results: it is excluded from the
  recipe hash, so the same recipe produces the same store path on any
  daemon (see [hashing](../reference/hashing.md)).
- An unknown runner name, a missing socket, or a malformed endpoint
  fails with an error naming it, before any image is pulled.
