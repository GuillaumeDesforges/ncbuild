# 0018 - Diataxis documentation structure

Status: In progress

## Problem

All user documentation lives in one long README: a quick start, the
recipe format, the build graph, CLI flags, the store, and the runners
are mixed in a single file with no organization by reader need. As the
feature set grows (0009-0016 all landed there), the README is becoming
hard to navigate and hard to extend without duplicating itself.

## Goal

The documentation follows the Diataxis framework: four quadrants,
each with a single job and a consistent voice, under `docs/`:

- `docs/tutorial/` — learning-oriented: a guaranteed worked path
  ("build your first ncbuild project") for a reader new to the tool.
- `docs/how-to/` — task-oriented: concrete recipes for specific
  goals (declare inputs, depend on another recipe, change the store
  location, pick a runner, force a rebuild, inspect a failed build).
- `docs/reference/` — information-oriented: neutral, complete
  descriptions of the machinery (CLI, recipe fields, hashing and
  store semantics, runners, environment variables).
- `docs/explanation/` — understanding-oriented: the why behind the
  design (content addressing, the fixed container layout, hash
  exclusions, graph scheduling, cache tradeoffs).

The README becomes a short landing page: what ncbuild is, a minimal
quick start, and links to the four quadrants. Nothing user-facing is
lost, and each fact is stated in exactly one place.

## Proposed approach

- Restructure `docs/` alongside the existing `docs/kanban/` (the
  kanban is project management, not documentation; leave it as is).
- Mine the current README and the kanban Result sections for
  content; distribute it by quadrant per the Diataxis principles.
- Cross-link between quadrants where a reader would jump (tutorial ->
  how-to/reference; reference -> explanation for rationale).
- Verify every factual claim against the code (the adversarial
  review must reproduce the behaviors, not just read the prose).

## Acceptance

- [ ] docs/ has the four Diataxis quadrants with content covering
      everything the README documents today
- [ ] README is a short landing page with a working quick start and
      links into docs/
- [ ] Every documented statement matches the actual behavior of the
      code (verified by an adversarial review)
- [ ] No user-facing fact is documented twice in conflicting terms
