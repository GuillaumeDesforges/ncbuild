# ncbuild

ncbuild is a declarative build system based on containers: you write
a recipe in `ncbuild.json` — an image, a command, the inputs it reads
— and `ncbuild build` runs the command in a container, copies the
output to a content-addressed store path, and prints it. The same
recipe built from the same inputs always lands on the same path, so
rebuilds are cache hits and recipes can depend on each other's
outputs without knowing where they are.

## Quick start

Build the binary and run the shipped example:

```bash
nix-build                                 # or: cargo build --release
export PATH="$PWD/result/bin:$PATH"       # or $PWD/target/release
cd examples/hello
ncbuild build
```

The last line is the output path; `cat "$(ncbuild build)/hello.txt"`
prints `hello world`. The full walkthrough — inputs, the store, a
two-recipe graph — is the
[tutorial](docs/public/tutorial/index.md).

## Documentation

The documentation is published at
<https://guillaumedesforges.github.io/ncbuild/>.

It follows the
[Diataxis](https://diataxis.fr) framework, one quadrant per reader
need:

- [Tutorial](docs/public/tutorial/index.md) — build your first ncbuild
  project, start to finish.
- [How-to guides](docs/public/how-to/index.md) — declare inputs, depend on
  another recipe, change the store location, build on another daemon,
  force a rebuild, inspect a failed build.
- [Reference](docs/public/reference/index.md) — the CLI, the recipe format,
  the container layout, hashing, the store, runners, environment
  variables, error behavior.
- [Explanation](docs/public/explanation/index.md) — the why: the
  content-addressed store, the fixed container layout, hash
  exclusions, graph scheduling, caching, failure handling.

## Roadmap

Upcoming work is planned on the kanban board, one issue file per
change: see [`docs/kanban/index.md`](docs/kanban/index.md).
