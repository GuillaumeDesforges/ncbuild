# ncbuild

ncbuild is a declarative build system based on containers: you write
a recipe in `ncbuild.json` — an image, a command, the inputs it reads
— and `ncbuild build` runs the command in a container, copies the
output to a content-addressed store path, and prints it. The same
recipe built from the same inputs always lands on the same path, so
rebuilds are cache hits and recipes can depend on each other's
outputs without knowing where they are.

This is the published documentation. The repository lives on
[GitHub](https://github.com/GuillaumeDesforges/ncbuild).

## Where to go next

The documentation follows the
[Diataxis](https://diataxis.fr) framework, one quadrant per reader
need:

- [Tutorial](tutorial/index.md) — build your first ncbuild project,
  start to finish.
- [How-to guides](how-to/index.md) — declare inputs, depend on
  another recipe, change the store location, and more.
- [Reference](reference/index.md) — the CLI, the recipe format, the
  container layout, hashing, the store, runners.
- [Explanation](explanation/index.md) — the why behind the design.

Upcoming work is planned on the [kanban
board](https://github.com/GuillaumeDesforges/ncbuild/blob/main/docs/kanban/index.md).
