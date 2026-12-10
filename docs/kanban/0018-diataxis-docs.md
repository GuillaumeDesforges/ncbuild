# 0018 - Diataxis documentation structure

Status: Done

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

- [x] docs/ has the four Diataxis quadrants with content covering
      everything the README documents today
- [x] README is a short landing page with a working quick start and
      links into docs/
- [x] Every documented statement matches the actual behavior of the
      code (verified by an adversarial review)
- [x] No user-facing fact is documented twice in conflicting terms

## Result

Docs-only change; no code touched. `docs/` now has the four Diataxis
quadrants (21 pages), `docs/kanban/` untouched:

- `docs/tutorial/index.md` — one narrative lesson, start to finish:
  build `examples/hello`, read the output, meet the cache, then a
  scratch project with an input, an input change moving the store
  path, and a two-recipe `greet`/`shout` graph. The tutorial shows the
  real deterministic store directory name of the hello example
  (`0681f9af...-hello`) as a reproducibility check.
- `docs/how-to/` — one page per goal, steps only: declare-inputs,
  depend-on-another-recipe, write-a-multi-recipe-project,
  change-the-store-location, build-on-another-daemon (runner names,
  colima profiles, sockets, tcp + the SSH tunnel),
  force-a-rebuild, inspect-a-failed-build, plus an index.
- `docs/reference/` — cli, recipe-format (field by field, types,
  defaults, validation), container-layout, hashing (the three hash
  layers, exclusions, pinning, the NAR symlink rule), store
  (precedence, emptiness semantics, writability probe), runners
  (every form, validation errors, fail-fast probing, the tcp
  plaintext warning), environment-variables, errors (exit codes, the
  two error output shapes, fail-fast order, propagation, container
  name collisions), plus an index.
- `docs/explanation/` — content-addressed-store (the Nix lineage, why
  inputs are hashed not outputs), fixed-container-layout (why
  `/ncbuild/store/<name>` instead of host paths), hash-exclusions
  (runner and store root, and how the view is guarded),
  graph-scheduling (plan-before-connect, toposort, the semaphore),
  caching (skip tradeoffs, the known partial-output caveat),
  failure-handling (propagation, lifecycle, deterministic names),
  plus an index.

README is a landing page: one-paragraph pitch, a quick start
(`nix-build`, PATH, `examples/hello`), the four quadrant links, and
the kanban pointer. It no longer states any fact that has a home in
docs/ — it links.

Decisions:

- One fact, one home: reference pages own the facts; how-to pages
  give steps and link for rules; explanation pages own rationale and
  link to reference for mechanics. Where a how-to needs a fact
  (e.g. the tcp plaintext warning), the how-to links to the
  reference section instead of restating it.
- Quadrant index pages (`docs/<quadrant>/index.md`) are the landing
  points; the tutorial is itself the tutorial quadrant's single page.
- Verified claims that turned out wrong during the walk and were
  fixed before committing: the failure error output has no
  `Error:`/`Caused by` scaffolding for graph failures (the scheduler
  flattens chains to one line: `recipe boom failed: container exited
  with status 7`), while early-phase failures keep the multi-cause
  chain.
- `XDG_RUNTIME_DIR` was added to the environment-variables page (it
  locates the podman socket) — the issue list omitted it.

Verification, all against the live Docker daemon with the
release binary (`nix-shell -p rustc cargo --run "cargo build
--release"`; `nix-build` also verified):

- Tutorial walked end to end as written: fresh-store hello build,
  output content, cache-hit skip, the scratch project, the input
  change moving the path (old output kept), the greet/shout graph
  (`GOOD EVENING`), and the transitive path move on a dependency
  input change. The README quick start run verbatim with
  `result/bin` on PATH.
- How-to spot checks: absolute input + `--debug` mount line, the
  same-name input collision error, the escaping-input error,
  `NCBUILD_STORE`, force-rebuild by deleting the path,
  `--keep-containers` (kept container, then removed by the next
  build of the same recipe), unknown JSON fields ignored, and
  `RUST_LOG` honored.
- `cargo test`: 114 passed. `tests/build_hello.sh` and
  `tests/build_graph.sh`: both passed.
- Link check across README.md and all 21 docs pages: 0 broken
  relative links; the three anchored links match their headings.

Review fix round (one follow-up commit, after the adversarial
review):

- HIGH, falsified live by the reviewer: the claim that a failed
  build's stdout is empty even if some recipes succeeded was wrong —
  a container's stdout is printed with `print!` onto ncbuild's own
  stdout. `reference/errors.md` now states the true behavior (no
  output paths are printed on failure; a failed build's stdout
  carries only what the containers printed to stdout, stderr the
  container stderr plus the log and error lines), reproduced live
  with a recipe echoing to both streams. The earlier Result note
  above ("prints nothing at all to stdout") was wrong the same way —
  the verification recipe only wrote to stderr — and is corrected
  here.
- The fail-fast order in `reference/errors.md` was wrong about cycle
  detection: cycles are rejected in the plan (after store resolution
  and the writability probe — verified live: a cyclic project with an
  unwritable store root reports the store error, not the cycle). The
  ordered list now matches the real sequence: parse -> validate ->
  store resolve + writability -> plan (toposort/cycle, input
  resolution + hashing) -> connect/probe -> build.
- One-fact-one-home enforced on the flagged duplicates: the
  "why there is no --force flag" rationale in the how-to is cut to a
  link to `explanation/caching.md`; the container-name lifecycle
  rule is stated in full only in `reference/errors.md` (cli.md, the
  inspect how-to and the failure-handling explanation now restate
  briefly and link); the store precedence list is stated in full
  only in `reference/store.md` (cli.md and the store how-to now
  link).
- The `org.ncbuild=true` label is now documented with its caveat
  (nothing consults it; leftover handling decides by name).
- `explanation/hash-exclusions.md` lost its development-narration
  clause ("was verified live: ..."), and the tutorial opening no
  longer ties the page to "this branch".

Fix-round verification: the HIGH reproduced live (failing recipe
echoing to stdout — its text lands on ncbuild's stdout, no output
paths printed, exit 1); the store-before-cycle order reproduced live;
`cargo test` 114 passed; link check across all pages: 0 broken
relative links, anchors resolve.
