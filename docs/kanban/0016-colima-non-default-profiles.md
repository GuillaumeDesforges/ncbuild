# 0016 - Support non-default Colima profiles

Status: In progress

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

- [ ] A recipe can build on a non-default Colima profile
- [ ] The error message names the missing profile
- [ ] README documents profile selection
