# Recipe format

A project is a file named `ncbuild.json` in the directory you run
`ncbuild build` from (the project root). The file is either one recipe
(a JSON object) or a list of recipes (a JSON array). An empty array and
any other shape are rejected. A list is parsed recipe by recipe, so a
bad recipe is reported with its index and its field error.

## Fields

| Field                | Type             | Required | Default | Description |
|----------------------|------------------|----------|---------|-------------|
| `name`               | string           | yes      | —       | Name of the recipe |
| `build_docker_image` | string           | yes      | —       | Docker image the build runs in |
| `inputs`             | array of strings | no       | `[]`    | Host paths the build reads |
| `executable`         | string           | yes      | —       | Executable to run in the container |
| `args`               | array of strings | no       | `[]`    | Arguments passed to the executable |
| `runner`             | string           | no       | unset   | OCI daemon to build with (see [runners](runners.md)) |
| `depends_on`         | array of strings | no       | `[]`    | Names of recipes to build first |

Unknown fields are ignored (and do not affect the store path; see
[hashing](hashing.md)).

### `name`

Names the store output directory (`<hash>-<name>`) and, for a
dependency, the consumer's mount point (`/ncbuild/store/<name>`).
Validation: non-empty, no `/`, not `.` or `..`, unique across the
project.

### `build_docker_image`

Any image reference the daemon can pull. Pulled, with the daemon's
reported OS and architecture, when not already present locally. Part
of the recipe hash.

### `inputs`

Host paths of files or directories the build reads. Each is
bind-mounted read-only in the container at its own flat name under
`/ncbuild/store/` (see [container layout](container-layout.md)).

Relative paths resolve lexically against the project root — the
recipe file's directory — and must stay under it: an input that pops
past the root with `..` is rejected ("escapes the project root"), as
is one resolving to the root itself (`""`, `"."`). Interior `..` that
stays inside the root (`input/../src`) resolves normally. Absolute
paths are used unchanged. `~` is not expanded. Containment is lexical:
a symlink inside the project pointing outside is followed at mount
time, and its target's content is not covered by the input hash.

Two inputs with the same file or directory name are rejected (they
would collide on one mount target); an input listed twice is mounted
once. An input without a file name (empty path, `/`) is rejected.

Hashing: the recipe hash covers `inputs` as written; the input hash
covers the resolved contents (see [hashing](hashing.md)).

### `executable`

Name or path of the executable run as the container's command. If it
is a bare name, the image's `PATH` resolves it, like `docker run`.

### `args`

Arguments appended after `executable` to form the container command:
`[executable, args...]`.

### `runner`

See [runners](runners.md). Excluded from the recipe hash.

### `depends_on`

Names of other recipes of the project, built first; each dependency's
output is bind-mounted read-only at `/ncbuild/store/<recipe name>` in
the consumer's container, and its build hash is folded into the
consumer's. Validation: names must exist in the project, each listed at
most once, no cycles (a cycle is reported with its members:
`dependency cycle: a -> b -> a`).
