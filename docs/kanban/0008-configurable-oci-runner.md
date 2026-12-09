# 0008 - Let a project decide which OCI runner to use

Status: Next up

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

- Where does the setting belong: recipe file, a project-level settings
  file (e.g. `ncbuild.settings.json`), a CLI flag `--runner`, or all
  three with a defined precedence (flag > settings > recipe > default)?
- Auto-detect an available runner when none is configured, or keep
  `connect_with_defaults`?
- Do remote endpoints (ssh, tcp) need to work in this issue or later?

## Acceptance

- [ ] A project can select `docker`, `orbstack`, `colima` or `podman` in
      its config and `ncbuild build` runs against that daemon
- [ ] With no `runner` configured, behavior is identical to today
- [ ] An unknown runner name or missing socket produces a clear error
- [ ] The recipe hash is unchanged by the `runner` field (unit test)
- [ ] Unit tests for runner-to-endpoint resolution
