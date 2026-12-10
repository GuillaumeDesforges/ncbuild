# The fixed container layout

Inside a build container, ncbuild presents a fixed layout: the command
writes to `$out` and reads inputs from `/ncbuild/store/<name>`. Recipes
never see host paths (the layout is specified in
[container layout](../reference/container-layout.md)).

## Why not mount inputs at their host paths

The first implementation of inputs did exactly that: each input was
bind-mounted at its host path inside the container. It worked, but it
tied every recipe to the host's directory structure — a recipe reading
`/home/me/data/frames` only built on machines that kept data there,
and the recipe file could not be shared. Since the recipe hash already
covers inputs as written (see [hashing](../reference/hashing.md)), the
host layout was the only thing standing between a recipe and being
portable.

The fix is the flat-name scheme: every input mounts at
`/ncbuild/store/<its own file or directory name>`. The name is the
input's basename, so it is readable in the recipe, and the path under
which it lives is ncbuild's own namespace, so it is identical on every
machine. A recipe that reads `/ncbuild/store/frames` builds wherever
`frames` comes from.

## Why one flat directory, and the collision rule

A flat namespace needs a collision rule. Two different inputs with
the same basename would fight over one mount point, and silently
shadowing one with the other would be the worst outcome — so ncbuild
rejects them up front, naming both paths and the target. The same
applies to an input colliding with a dependency's mount. An input
listed twice, on the other hand, is harmless and mounts once.

## Why dependencies use the same scheme

When the build graph landed, dependency outputs needed a mount
convention too. They reuse the flat-name scheme keyed by the *recipe
name*: a consumer reads `/ncbuild/store/hello` without ever knowing
the content-addressed path of hello's output — which the consumer
could not predict before hello was built anyway. One convention,
consistent for inputs and dependencies alike: everything a build
reads is under `/ncbuild/store/`, everything it writes is under
`$out`.

## Why read-only

Inputs and dependency outputs are mounted read-only. A build that
mutates its inputs would be a build whose cache key lies — the store
path pins the inputs as they were, and a mutated input is no longer
that. Read-only mounts make the lie impossible, and mounts are cheaper
than copies.
