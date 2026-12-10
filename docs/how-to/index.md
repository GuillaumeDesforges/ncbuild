# How-to guides

Task-oriented recipes: each page gets one specific job done. They
assume you know the basics — if you do not, start with the
[tutorial](../tutorial/index.md). Facts live in the
[reference](../reference/index.md); reasoning lives in the
[explanation](../explanation/index.md).

- [Declare inputs](declare-inputs.md) — give a recipe host files or
  directories to read, relative or absolute.
- [Make a recipe depend on another](depend-on-another-recipe.md) —
  build one recipe's output into another's container.
- [Write a multi-recipe project](write-a-multi-recipe-project.md) —
  declare several recipes in one `ncbuild.json`.
- [Change the store location](change-the-store-location.md) — `--store`,
  `NCBUILD_STORE`, the XDG default.
- [Build on another daemon](build-on-another-daemon.md) — runner names,
  colima profiles, unix sockets, tcp endpoints.
- [Force a rebuild](force-a-rebuild.md) — delete the store path.
- [Inspect a failed build](inspect-a-failed-build.md) — `--keep-containers`.
