# Failure handling

What happens when a recipe fails, and how containers live and die
around it. The observable behavior is specified in
[error behavior](../reference/errors.md); this page explains why it
is shaped that way.

## Propagation

A failed recipe fails the whole build: its consumers never start
(building them would mean mounting an output that was never produced),
while unrelated recipes run to completion. The scheduler awaits every
task before returning the first error, rather than aborting on it —
aborting would drop the in-flight tasks and leave their containers
running with nobody left to clean them up (see
[graph scheduling](graph-scheduling.md)). The first error is the one
reported; later ones are logged as warnings, so a multi-failure build
does not hide its other failures.

The container's logs are always printed, whether the exit status is
zero or not: the build's own output is the main clue when it fails.
The exit status is extracted from the daemon's wait response — a
nonzero status surfaces as an error carrying the code, not as a
silent status field, and the error is prefixed with the recipe name.

## The container lifecycle

A build container is named `ncbuild-<build hash>` — deterministic,
because the hash is known before the build starts. That name is
ncbuild's own namespace, and the whole lifecycle follows from it
(the rules are listed in
[error behavior](../reference/errors.md#container-name-collisions)):

- **Removal is the default** because the name is deterministic: it
  exists to be reused by the next build of the same recipe, not to
  be kept around. `--keep-containers` is the deliberate exception,
  for inspection.
- **A stopped leftover is removed before create** because the
  deterministic name would otherwise make the create call fail with
  a name conflict — the leftover is ncbuild's own from a crashed run
  or an earlier `--keep-containers` build, and nothing else can hold
  it.
- **A running leftover is refused, not killed.** With the
  deterministic name, a running container with the name means another
  ncbuild build of the same recipe is live; force-removing it would
  kill that build — precisely the bug the refusal prevents (two
  concurrent builds of the same recipe used to kill each other's
  containers). Killing a build behind the user's back is worse than
  failing with an explanation, so ncbuild fails and names the
  container instead.

## Why deterministic names at all

The build hash already identifies a recipe-plus-inputs combination
uniquely (see [hashing](../reference/hashing.md)); using it for the
container name means two concurrent builds of the *same* recipe collide
on the name — and are forced to notice each other — while builds of
*different* recipes cannot. The collision is the feature: it is the
guard that makes the concurrent-same-recipe case fail loudly instead
of silently interfering.
