# Reference

Neutral, complete descriptions of what ncbuild does. No steps, no
rationale — the [how-to guides](../how-to/index.md) cover tasks and the
[explanation](../explanation/index.md) covers the why.

- [CLI](cli.md) — `ncbuild build` and its flags.
- [Recipe format](recipe-format.md) — the `ncbuild.json` file, field by
  field.
- [Container layout](container-layout.md) — `$out`, `/ncbuild/store/`,
  dependency mounts.
- [Hashing and store paths](hashing.md) — the recipe hash, the input
  hash, the dependency fold, exclusions, pinning.
- [Store](store.md) — the store root, precedence rules, writability.
- [Runners](runners.md) — every runner form, validation, fail-fast.
- [Environment variables](environment-variables.md) — `DOCKER_HOST`,
  `NCBUILD_STORE`, `XDG_CACHE_HOME`, `HOME`, `XDG_RUNTIME_DIR`,
  `RUST_LOG`.
- [Error behavior](errors.md) — exit codes, failure output, lifecycle.
