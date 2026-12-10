# How to make a recipe depend on another

Build one recipe's output into another recipe's container, in order.
This assumes a project with at least two recipes (see
[write a multi-recipe project](write-a-multi-recipe-project.md) for the
file shape).

## Add the dependency

List the producer's recipe name in the consumer's `depends_on`:

```json
[
  {
    "name": "hello",
    "build_docker_image": "bitnami/minideb",
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out && echo 'hello' > $out/hello.txt"]
  },
  {
    "name": "world",
    "build_docker_image": "bitnami/minideb",
    "depends_on": ["hello"],
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out && echo \"$(cat /ncbuild/store/hello/hello.txt) world\" > $out/world.txt"]
  }
]
```

Build the project:

```bash
ncbuild build
```

`hello` builds first; when it succeeds, `world` runs with `hello`'s
output bind-mounted read-only at `/ncbuild/store/hello` — the
dependency's recipe name. Read it there; do not look up the hashed
store path yourself.

## What to know

- `depends_on` names recipes of the same project; an unknown name is
  rejected, and each dependency may be listed once.
- A dependency's build hash is folded into the consumer's, so a
  rebuilt dependency moves the consumer's store path too (see
  [hashing](../reference/hashing.md)).
- A failing dependency stops its consumers; the build fails with the
  dependency named (see [errors](../reference/errors.md)).
- If the dependency's name collides with one of your input names
  (`input/foo` and a recipe named `foo`), the build is rejected; rename
  the input.
