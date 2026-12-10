# How to write a multi-recipe project

Declare several recipes in one `ncbuild.json` and build them as a
graph. The complete file rules live in the
[recipe format reference](../reference/recipe-format.md).

## Write the file

Replace the single recipe object with a JSON array of recipe objects:

```json
[
  {
    "name": "hello",
    "build_docker_image": "bitnami/minideb",
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out && echo 'hello' > $out/hello.txt"]
  },
  {
    "name": "bye",
    "build_docker_image": "bitnami/minideb",
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out && echo 'goodbye' > $out/bye.txt"]
  }
]
```

A single object remains valid and builds exactly as before.

## Build

```bash
ncbuild build
```

`ncbuild build` builds every recipe of the project: one output path
per line, dependencies first. There is no per-recipe target selection
— the cache makes full builds cheap (unchanged recipes are skipped).

## Wire dependencies

Add `depends_on` to a recipe to build it after others and mount their
outputs (see [make a recipe depend on another](depend-on-another-recipe.md)).

## Rules that bite

- Recipe names must be unique, non-empty, free of `/`, and not `.` or
  `..`: they name the store output directory and the dependency mount
  point.
- `depends_on` must name recipes of this file, at most once each.
- A dependency cycle is rejected with an error naming it
  (`dependency cycle: a -> b -> a`).
- An empty array is rejected.
