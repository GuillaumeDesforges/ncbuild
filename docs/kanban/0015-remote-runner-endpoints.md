# 0015 - Remote runner endpoints (ssh, tcp)

Status: In progress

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

- [ ] A recipe with a remote runner builds against the remote daemon
- [ ] An unreachable remote endpoint fails fast with a clear error
- [ ] README documents the remote forms
