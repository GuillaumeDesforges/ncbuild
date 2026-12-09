# 0008 - Let a project decide which OCI runner to use

Status: Done

## Problem

`ncbuild` hardcodes a single way to reach the container runtime:
`cli/build.rs` calls `Docker::connect_with_defaults()`, which resolves to
whatever `DOCKER_HOST` points at, otherwise the local Docker socket. Many
developers do not run Docker Desktop: OrbStack, Colima, Podman and
Rancher Desktop are common alternatives, and today a project has no way
to say which runner `ncbuild build` must use.

## Goal

A project can decide, from its own configuration, which OCI runner runs
the build: `docker`, `orbstack`, `colima`, `podman`, or an explicit
socket/endpoint.

## Proposed approach

- Add an optional `runner` field to `ncbuild.json`, e.g. `"runner": "orbstack"`.
  The field must be optional and default to today's behavior
  (`Docker::connect_with_defaults`).
- Map well-known runner names to their endpoints:
  - `docker`: `/var/run/docker.sock` or `DOCKER_HOST`
  - `orbstack`: `~/.orbstack/run/docker.sock`
  - `colima`: `~/.colima/default/docker.sock` (respect the active context)
  - `podman`: `$XDG_RUNTIME_DIR/podman/podman.sock`
  - explicit form, e.g. `"runner": { "socket": "/path/to.sock" }` or a URL
- In `cli/build.rs`, resolve the runner before connecting and use bollard's
  explicit connection constructors (unix socket path / HTTP endpoint)
  instead of `connect_with_defaults()` when a runner is configured.
- Validate the endpoint early: if the socket does not exist, fail with an
  actionable error (e.g. "orbstack socket not found at ~/.orbstack/run/docker.sock
  - is OrbStack running?").
- `Recipe::hash()`: the runner must NOT change the output hash, since it
  does not change what is built. Exclude the field from the canonical
  serialization used for hashing (`#[serde(skip)]` on a dedicated config
  struct, or hash a canonical subset).

## Open questions

- ~~Where does the setting belong?~~ Decided: an optional `runner` field
  in `ncbuild.json`. No CLI flag or settings file for now.
- ~~Auto-detect a runner when none is configured?~~ Decided: no. Keep
  `connect_with_defaults` (honors `DOCKER_HOST`) so behavior is
  unchanged.
- Remote endpoints (ssh, tcp): out of scope for this issue; the explicit
  socket form keeps the door open.

## Vertical slices

- Slice A (independent): parse the optional `runner` field in `Recipe`,
  exclude it from `Recipe::hash()`, default behavior unchanged.
- Slice B (independent): runner name to endpoint resolution
  (docker/orbstack/colima/podman + explicit socket), existence check,
  clear errors, unit tests.
- Slice C (depends on A + B): wire resolution into the connection in
  `cli/build.rs`, end-to-end build.
- Slice D (depends on C): README + example update.

## Acceptance

- [x] A project can select `docker`, `orbstack`, `colima` or `podman` in
      its config and `ncbuild build` runs against that daemon
- [x] With no `runner` configured, behavior is identical to today
- [x] An unknown runner name or missing socket produces a clear error
- [x] The recipe hash is unchanged by the `runner` field (unit test)
- [x] Unit tests for runner-to-endpoint resolution

## Result

Implemented in slices A-D (see Vertical slices), each adversarially
reviewed (two rounds, 0 critical/0 high; all medium findings fixed).
`runner` is an optional `ncbuild.json` field; `docker` and unset mean
the default connection. The daemon is probed (`negotiate_version`)
before the first pull, so dead sockets and API version mismatches fail
with the endpoint named.

Follow-ups (not blocking, candidate future issues):

- remote endpoints (`ssh://`, `tcp://`) — the `unix://` form keeps the
  door open
- non-default colima profiles: ncbuild always connects to the
  `default` profile; the error message says so
- the store path hash covers recipe fields but not input contents:
  changing an input's content does not change the output path
