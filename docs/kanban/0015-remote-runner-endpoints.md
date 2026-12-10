# 0015 - Remote runner endpoints (ssh, tcp)

Status: Done

From the 0008 Result section: "remote endpoints (`ssh://`, `tcp://`)
— the `unix://` form keeps the door open". Deliberately out of scope
for 0008, never turned into an issue until now.

## Problem

A recipe can only select local daemons: the four runner names and the
`unix:///path/to/socket` form all resolve to local sockets. A recipe
cannot say "build on the big remote machine" the way `DOCKER_HOST=
ssh://user@host` does for the Docker CLI.

## Goal

A recipe can point `runner` at a remote daemon, e.g. `ssh://` or
`tcp://` endpoints, and `ncbuild build` builds there.

## Proposed approach

- Extend `runner::resolve` to parse `ssh://` and `tcp://` forms.
- For ssh, reuse Docker's convention (ssh proxy / `DOCKER_HOST`
  semantics) so users' existing mental model transfers.
- Keep the runner out of the recipe hash, per 0008.
- Probe the remote daemon like local ones (dead endpoint fails fast).

## Open questions

- Which forms to support first: `tcp://` is simpler (bollard has an
  HTTP constructor), `ssh://` needs a proxy process.
- TLS for tcp endpoints: require it, or plain + warn?

## Acceptance

- [x] A recipe with a remote runner builds against the remote daemon
- [x] An unreachable remote endpoint fails fast with a clear error
- [x] README documents the remote forms

## Result

`tcp://host:port` is implemented as the remote form: `runner::resolve`
returns `Endpoint::Tcp(host:port)` and `connect` uses bollard's
`connect_with_http` (unsecured HTTP, matching Docker's 2375 semantics).
The port must be explicit and non-zero, with no path suffix; hosts
containing `:` must be IPv6-bracketed (`tcp://[::1]:2375`); empty
hosts, missing ports and non-numeric ports are rejected in `resolve`,
before any connection attempt.
`connect_with_http` is behind bollard's default `http` feature, so no
Cargo.toml change was needed.

Decisions on the open questions:

- `tcp://` first. `ssh://` is rejected with a clear "not supported
  yet" error pointing at `tcp://` + an SSH tunnel
  (`ssh -L 2375:/var/run/docker.sock user@host`): bollard's ssh
  transport needs the non-default `ssh` cargo feature (pulling the
  `openssh` crate and a runtime `ssh` binary) and cannot be exercised
  in this environment (no remote machine). The tunnel covers the same
  use case with zero new dependencies.
- TLS: not supported, plain HTTP only (that is what bollard's HTTP
  constructor does). Documented in the README; a `tls://` form would
  need bollard's `ssl` feature and cert management — a separate issue
  if ever needed.

The runner stays out of the recipe hash: the tcp integration build
(verified with socat forwarding 127.0.0.1:2375 to the local daemon)
produced the same store path as the local build. An unreachable
endpoint fails at the `negotiate_version` probe with the endpoint
named: "failed to reach runner tcp endpoint tcp://host:port: is the
daemon running?".
