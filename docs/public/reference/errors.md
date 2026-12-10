# Error behavior

`ncbuild build` exits 0 on success and 1 on any failure. On failure
the error and its cause chain are printed to stderr. Two shapes occur:

- Failures from the build graph (a recipe's container failing, a
  dependency failure) are reported on one line, causes separated by
  `: `:

  ```console
  recipe boom failed: container exited with status 7
  ```

- Failures from earlier phases keep their full chain:

  ```console
  failed to hash the inputs of recipe missing

  Caused by:
      0: failed to hash input /tmp/howto/input/nope.txt
      1: failed to read the metadata of /tmp/howto/input/nope.txt
      2: No such file or directory (os error 2)
  ```

## Fail-fast order

Cheap checks run before expensive ones, so a broken project fails
before any image is pulled:

1. `ncbuild.json` is parsed and the recipe names and `depends_on`
   entries validated: a bad recipe in a list reports its index and the
   missing field; duplicate or unusable names, and unknown or
   duplicated dependencies are rejected.
2. The store root is resolved, created if missing, and probed for
   writability.
3. The graph is planned: recipes are topologically sorted — a cycle is
   rejected here, naming its members (`dependency cycle: a -> b ->
   a`) — then every input is resolved and hashed (a missing input
   fails here).
4. Each distinct runner is resolved, validated and probed
   (`negotiate_version`), so a dead endpoint fails before the first
   image pull.
5. Mounts are validated (same-named inputs, input/dependency
   collisions, inputs without a file name).

## A failing recipe

The container's full stdout and stderr are printed — they are the main
clue — then the build fails with the recipe named and the container's
exit status:

```console
[2026-12-10T09:42:04Z INFO  ncbuild::builder::builder] Building boom
[2026-12-10T09:42:04Z INFO  ncbuild::builder::builder] Output path: /tmp/store/8f2b8d5f...-boom
boom went bust
recipe boom failed: container exited with status 7
```

No output paths are printed on failure: paths are printed only after
the whole build succeeds. A failed build's stdout carries only what
the containers themselves printed to stdout; stderr carries what the
containers printed to stderr, plus the log and error lines.

Propagation:

- Consumers of a failed recipe never start:
  `recipe consumer: dependency boom failed: ...`.
- Unrelated recipes run to completion and their containers are cleaned
  up; the scheduler awaits every task before returning, so no
  container is left running by the error path.
- The first error is the one reported; any other failure is logged as
  `recipe <name> also failed: ...`.

## Container name collisions

Containers are named `ncbuild-<build hash>`. Before creating a
container, ncbuild inspects that name:

- a **stopped** leftover (from a crashed run, or a previous
  `--keep-containers` run) is removed;
- a **running** one is another ncbuild build of the same recipe: the
  build refuses with
  `another ncbuild build of recipe <name> is in progress: container
  ncbuild-<hash> is running, wait for it to finish or remove the
  container yourself` instead of killing it.

ncbuild's own containers carry the label `org.ncbuild=true`. The
label is not consulted anywhere yet (see issue 0017 on the kanban
board); leftover handling decides by container name.
