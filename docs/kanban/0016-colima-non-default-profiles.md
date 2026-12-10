# 0016 - Support non-default Colima profiles

Status: Done

From the 0008 Result section: "non-default colima profiles: ncbuild
always connects to the `default` profile; the error message says so".

## Problem

`runner::resolve` maps `colima` to `$HOME/.colima/default/docker.sock`
only. Users with other profiles (`colima start -p work`) get a
misleading "socket not found" hint pointing at a socket they never use.

## Goal

A project can build on any Colima profile, and the error for a stopped
profile names that profile.

## Proposed approach

- Let the recipe name the profile, e.g. `"runner": "colima:work"` or
  a `colima_profile` field; map it to
  `$HOME/.colima/<profile>/docker.sock`.
- Alternatively or additionally, honor Colima's active context if it
  can be detected reliably (`colima list`, or the socket that exists).
- Keep the runner (and profile) out of the recipe hash, per 0008.

## Open questions

- Syntax: `colima:work` runner string vs. structured field?
- Context detection: is "the profile whose socket exists" good enough,
  or too magical?

## Acceptance

- [x] A recipe can build on a non-default Colima profile
- [x] The error message names the missing profile
- [x] README documents profile selection

## Result

Implemented as the `colima:<profile>` runner string (e.g.
`"runner": "colima:work"`), mapped to
`$HOME/.colima/<profile>/docker.sock`; plain `colima` keeps meaning the
`default` profile. Open questions resolved:

- Syntax: the runner string, not a structured field — it stays one
  optional field and needs no schema change.
- Context detection: dropped as too magical; the profile is always
  explicit in the recipe, so the same recipe builds identically on
  any machine.

The profile name is validated (non-empty, no `/`, and not `.` or `..`)
because it is interpolated into a socket path. The missing-socket
error names the profile and the command to start it, e.g.
`colima socket not found at ~/.colima/work/docker.sock: is colima
running? start the 'work' profile with: colima start -p work`. The
runner (profile included) stays out of the recipe hash; unit tests
cover profile mapping, the profile-naming error, and rejected profile
names. The integration test (`tests/build_hello.sh`) still passes.
