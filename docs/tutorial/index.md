# Tutorial: build your first ncbuild project

This lesson walks you from nothing to a two-recipe build graph. You
will build the shipped `hello` example for real, read its output from
the store, then start a project of your own: a recipe with an input,
and a second recipe that consumes the first one's output. Every
command below has been run against a live Docker daemon on this
branch.

## What you need

- A machine with an OCI daemon running (this lesson uses Docker; see
  [how to build on another daemon](../how-to/build-on-another-daemon.md)
  for the alternatives ncbuild knows).
- The `ncbuild` binary, built from this repository. Either:

  ```bash
  nix-build                # produces ./result/bin/ncbuild
  ```

  or, with a Rust toolchain:

  ```bash
  cargo build --release   # produces ./target/release/ncbuild
  ```

  Put the binary on your `PATH` (or substitute its full path in the
  commands below). This lesson assumes `ncbuild` resolves.

## Step 1: build the hello example

The repository ships a complete project in `examples/hello`. It has
one recipe in `examples/hello/ncbuild.json`:

```json
{
  "name": "hello",
  "build_docker_image": "bitnami/minideb",
  "runner": "docker",
  "inputs": ["input/greeting.txt"],
  "executable": "/bin/sh",
  "args": ["-c", "mkdir -p $out && cp /ncbuild/store/greeting.txt $out/hello.txt"]
}
```

Build it from the project's directory:

```bash
cd examples/hello
ncbuild build
```

You will see progress on stderr and, on the last stdout line, the
path of the output:

```console
$ ncbuild build
[2026-12-10T09:36:24Z INFO  ncbuild::cli::build] Store path: /home/you/.cache/ncbuild
[2026-12-10T09:36:24Z INFO  ncbuild::cli::build] Runner: the default Docker connection (DOCKER_HOST or the local Docker socket)
[2026-12-10T09:36:24Z INFO  ncbuild::builder::builder] Building hello
[2026-12-10T09:36:24Z INFO  ncbuild::builder::builder] Output path: /home/you/.cache/ncbuild/0681f9afe224ae52d2ed086d468308a6edef2663e5574b06f2df5b3804ee9848-hello
/home/you/.cache/ncbuild/0681f9afe224ae52d2ed086d468308a6edef2663e5574b06f2df5b3804ee9848-hello
```

What happened: ncbuild read the recipe, resolved the input
`input/greeting.txt` against the project directory, hashed the recipe
and the input's contents, and pulled `bitnami/minideb` (skipped if the
image is already local). It then ran a container whose command was
`/bin/sh -c 'mkdir -p $out && cp /ncbuild/store/greeting.txt $out/hello.txt'`,
with the input bind-mounted read-only at `/ncbuild/store/greeting.txt`
and `$out` pointing at the final store path shown above. When the
container exited 0, ncbuild copied `$out` out of the container to that
path and printed it. Every fact here has a
[reference page](../reference/index.md); the
[recipe format](../reference/recipe-format.md) and the
[container layout](../reference/container-layout.md) are the two to
come back to.

The store directory name is deterministic: the same recipe built from
the same input contents always lands on the same `<hash>-hello` path,
on any machine. If your output path ends in
`0681f9afe224ae52d2ed086d468308a6edef2663e5574b06f2df5b3804ee9848-hello`,
you built exactly what this tutorial built.

## Step 2: read the output

```bash
cat "$(ncbuild build)/hello.txt"
```

```console
hello world
```

The directory holds one file, `hello.txt`, copied from
`input/greeting.txt` by the recipe's command. The content came from
the mounted input; the recipe's `cp` source
(`/ncbuild/store/greeting.txt`) is the fixed container path of the
input, not its host path.

## Step 3: rebuild and meet the cache

Run the build again:

```console
$ ncbuild build
[...]
[2026-12-10T09:36:26Z INFO  ncbuild::cli::build] Recipe hello is up to date at /home/you/.cache/ncbuild/0681f9afe224ae52d2ed086d468308a6edef2663e5574b06f2df5b3804ee9848-hello
/home/you/.cache/ncbuild/0681f9afe224ae52d2ed086d468308a6edef2663e5574b06f2df5b3804ee9848-hello
```

No container ran: the output path already exists in the store, so the
recipe is a cache hit and the build is skipped. The path is printed
anyway. Skipping is the default; there is no flag for it (to force a
rebuild, see [how to force a rebuild](../how-to/force-a-rebuild.md)).

## Step 4: start your own project

Move out of the example and create a project anywhere — a scratch
directory is fine:

```bash
mkdir -p ~/ncbuild-tutorial/input
cd ~/ncbuild-tutorial
echo 'good morning' > input/greeting.txt
```

Write `ncbuild.json` in that directory:

```json
{
  "name": "greet",
  "build_docker_image": "bitnami/minideb",
  "inputs": ["input/greeting.txt"],
  "executable": "/bin/sh",
  "args": ["-c", "mkdir -p $out && cp /ncbuild/store/greeting.txt $out/greeting.txt"]
}
```

and build:

```console
$ ncbuild build
[...]
/home/you/.cache/ncbuild/<hash>-greet
```

Check the output, then check the cache:

```bash
cat "$(ncbuild build)/greeting.txt"   # good morning
```

The recipe is the same idea as `hello`: the input mounts read-only
under `/ncbuild/store/`, the command copies it into `$out`, and the
output lands at a content-addressed path. The full rules for inputs —
relative versus absolute, what stays inside the project — live in
[how to declare inputs](../how-to/declare-inputs.md).

## Step 5: change the input, watch the path move

Content addressing means the input's contents are part of the path:

```bash
echo 'good evening' > input/greeting.txt
ncbuild build
```

The output path is now a different `<hash>-greet` directory (the old
one still exists), and:

```bash
cat "$(ncbuild build)/greeting.txt"   # good evening
```

The recipe did not change — only the input content did, and that was
enough to move the store path. This is what makes the cache safe to
trust: a path always holds the output of exactly one recipe-plus-inputs
combination. Why the store works this way is covered in
[the explanation of the content-addressed store](../explanation/content-addressed-store.md).

## Step 6: add a second recipe that depends on the first

Real projects have more than one step. Turn the recipe file into a
JSON array and add a `shout` recipe that consumes `greet`'s output,
with `depends_on` naming the recipe it builds after:

```json
[
  {
    "name": "greet",
    "build_docker_image": "bitnami/minideb",
    "inputs": ["input/greeting.txt"],
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out && cp /ncbuild/store/greeting.txt $out/greeting.txt"]
  },
  {
    "name": "shout",
    "build_docker_image": "bitnami/minideb",
    "depends_on": ["greet"],
    "executable": "/bin/sh",
    "args": ["-c", "mkdir -p $out && tr a-z A-Z < /ncbuild/store/greet/greeting.txt > $out/shout.txt"]
  }
]
```

Build it:

```console
$ ncbuild build
[...]
/home/you/.cache/ncbuild/<hash>-greet
/home/you/.cache/ncbuild/<hash>-shout
```

Two paths this time, one per recipe, dependencies printed first.
`greet` was a cache hit from step 5 and was skipped; `shout` ran in a
container of its own, with `greet`'s output bind-mounted read-only at
`/ncbuild/store/greet` — the dependency's recipe name, not its hashed
store path. Read the result:

```bash
cat "$(ncbuild build | grep -- '-shout$')/shout.txt"   # GOOD EVENING
```

The dependency wiring is transitive: if `greet`'s input changes, both
recipes get new store paths, so `shout` is rebuilt too — automatically,
because `greet`'s build hash is folded into `shout`'s. How the graph is
scheduled is explained in
[graph scheduling](../explanation/graph-scheduling.md); the steps to
write such a project are in
[how to make a recipe depend on another](../how-to/depend-on-another-recipe.md).

## Recap

You built a recipe with an input, read its output from a
content-addressed store, saw the cache skip a rebuild, saw an input
change move the store path, and wired two recipes into a build graph.
From here:

- [How-to guides](../how-to/index.md) — specific tasks: change the
  store location, build on another daemon, inspect a failed build.
- [Reference](../reference/index.md) — the recipe format, the CLI,
  hashing, runners, environment variables, error behavior.
- [Explanation](../explanation/index.md) — the why behind the store,
  the fixed container layout, and the graph scheduler.
