# How to inspect a failed build

When a recipe's container exits nonzero, ncbuild fails the build and
prints the container's full stdout and stderr — usually that is all you
need. To poke at the container itself, keep it around.

## Keep the container

```bash
ncbuild build --keep-containers
```

On failure the container is not removed; ncbuild logs:

```console
[... WARN  ncbuild::builder::builder] Keeping container <container id>
```

## Inspect it

```bash
docker logs <container id>
docker inspect <container id>
docker cp <container id>:/path/in/container /tmp/local-copy
```

The container is stopped, not running. Its name is deterministic —
`ncbuild-<build hash>` — so `docker ps -a --filter name=ncbuild-` lists
it too.

## Clean up

The next build of the same recipe removes the leftover container
before creating its own, so simply fixing the recipe and rebuilding
also cleans up. A leftover container is only removed when that recipe
builds again; remove it sooner with:

```bash
docker rm --force <container id>
```

## What to know

- The build's error already names the recipe and the container's exit
  status: `recipe boom failed: container exited with status 7` (see
  [errors](../reference/errors.md)).
- Without `--keep-containers`, a failed build's container is removed
  after its logs are printed.
- A leftover container left *running* is refused, not killed: ncbuild
  treats it as another build of the same recipe in progress.
