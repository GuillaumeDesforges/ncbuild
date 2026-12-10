# 0017 - Review leftovers: container label, test portability, shared test env lock

Status: Backlog

From the adversarial reviews of issues 0009-0016 (see each issue's
Result section for the full review context). All findings are Low or
Medium; none blocks the shipped behavior.

## Problem

Three small leftovers survived the 0009-0016 review cycles:

1. `builder.rs` sets an `org.ncbuild=true` label on every container
   but never consults it: `remove_leftover_container` decides by name
   only, so a user's coincidentally-named stopped container would be
   force-removed (running ones are already protected by the running
   check).
2. `tests/build_graph.sh` measures elapsed time with `date +%s%N`,
   which is GNU-only: on macOS (`date` from BSD) the script breaks.
3. The env-mutating unit tests in `store.rs` and `runner.rs` each hold
   a private `ENV_LOCK` mutex, so the two modules can still mutate the
   process environment concurrently with each other — precisely what
   makes `set_var` unsafe. `non_empty_var` is also duplicated between
   `store.rs` and `runner.rs`.
4. The 0012 cache skip trusts "output path exists" — a crash mid-
   extract leaves a partial output that a later build would treat as
   a cache hit.

## Goal

Leftover robustness polish: the container label either used or
removed, portable integration tests, one shared env-test lock, and a
partial-output-proof cache key.

## Proposed approach

- `remove_leftover_container`: refuse to touch any container without
  the `org.ncbuild` label, or drop the label entirely.
- `build_graph.sh`: use `$SECONDS` or `date +%s` deltas instead of
  `%s%N`.
- Move `ENV_LOCK` to a shared `#[cfg(test)]` support module used by
  both `store.rs` and `runner.rs`; share `non_empty_var`.
- Cache key: write a completion marker (e.g. a `.ncbuild-done` file)
  into the output directory after extraction and skip only when it is
  present.

## Acceptance

- [ ] The `org.ncbuild` label is either consulted or removed
- [ ] `tests/build_graph.sh` runs on BSD `date` systems
- [ ] Env-mutating tests across modules are serialized by one shared lock
- [ ] A partial output directory is rebuilt, not skipped
