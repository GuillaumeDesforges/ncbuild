# How to force a rebuild

Skipping is the default: a recipe whose output path already exists in
the store is a cache hit and its build is skipped. There is no `--force`
flag — forcing a rebuild means removing the recipe's output path, so
the next build no longer finds it.

## Find the output path

The last build printed it, one line per recipe. If you did not keep
it, rerun the build — a cache hit is cheap and prints the same path:

```console
$ ncbuild build
[... INFO  ncbuild::cli::build] Recipe hello is up to date at /home/you/.cache/ncbuild/0681f9af...-hello
/home/you/.cache/ncbuild/0681f9af...-hello
```

## Delete it

```bash
rm -rf /home/you/.cache/ncbuild/0681f9af...-hello
ncbuild build
```

The recipe builds again, and the container that runs overwrites the
path wholesale with the fresh output.

## In a graph

Deleting one recipe's path is usually enough: its consumers' store
paths fold its build hash, so they still point at output built from the
deleted recipe's inputs — unchanged. Delete a consumer's path too only
when you want that consumer rerun. To rebuild everything, delete every
path the build prints, or point `--store` at an empty directory and
rebuild from scratch (the outputs are addressed by content, so a fresh
root reproduces the same `<hash>-<name>` paths).

## Why there is no flag

The skip is an existence check on a content-addressed path: if the path
exists, a build with exactly this recipe and these inputs already
succeeded there, so rerunning cannot produce anything different —
unless the build itself is nondeterministic. Deleting the path is the
honest override. The tradeoffs, including the partial-output caveat,
are covered in [caching](../explanation/caching.md).
