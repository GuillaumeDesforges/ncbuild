# Hash exclusions

Two things deliberately cannot change a build's store path: the
`runner` field and the store root. Both exclusions answer the same
question — *does this affect what the build produces?* If the answer
is no, the thing must stay out of the hash, or store paths stop being
comparable across machines.

## The runner

The same recipe can build on Docker, OrbStack, a colima profile, a
podman socket, or a remote daemon (see
[runners](../reference/runners.md)). The daemon is a transport: it
changes *where* the container runs, not *what* the recipe's command
computes. If the runner were hashed, building the identical project
on a laptop (OrbStack) and a CI machine (Docker) would produce two
different store paths for the same output — and cache hits, the
cross-machine sharing of store paths, everything content addressing
buys (see
[the content-addressed store](content-addressed-store.md)) would
break on an irrelevant configuration difference.

## The store root

The store root is not a recipe field at all, so it cannot leak into
the hash by accident — but the consequence is worth stating: the same
recipe lands on the same `<hash>-<name>` directory under whichever
root is configured (see [store](../reference/store.md)). A build in a
scratch store and a build in the default cache agree on the output's
identity; only its location differs.

## How the exclusion is enforced

The recipe hash serializes a dedicated view of the recipe containing
only the output-defining fields; `runner` is simply not in it (see
[hashing](../reference/hashing.md)). The view is mirrored by hand
rather than derived, which is the risk: a new recipe field that
affects the output but is forgotten in the view would silently stop
changing store paths — two different recipes colliding on one path.
A unit test closes that hole by asserting the view covers every
recipe field except the deliberately excluded ones, so adding a
field forces the decision "hashed or excluded" to be made explicitly.
The `runner` exclusion itself is pinned by tests asserting the hash
is unchanged by any runner value, and was verified live: builds of
the same recipe over a local socket and over a forwarded tcp
endpoint produced the same store path.

## The other side of the tradeoff

Excluding the runner means ncbuild assumes the daemons are
interchangeable. A daemon misbehaving or an image meaning something
different on two daemons would produce different outputs at the same
path. That is accepted: the OCI image the recipe names pins the
build environment, and the daemon is only asked to run it.
