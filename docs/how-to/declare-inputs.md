# How to declare inputs

Give a recipe host files or directories to read during the build. The
full validation rules live in the
[recipe format reference](../reference/recipe-format.md); this page is
the working procedure.

## Declare a relative input

Add the path to `inputs`, relative to the project root (the directory
holding `ncbuild.json`):

```json
{
  "name": "greet",
  "build_docker_image": "bitnami/minideb",
  "inputs": ["input/greeting.txt"],
  "executable": "/bin/sh",
  "args": ["-c", "cp /ncbuild/store/greeting.txt /tmp/ && mkdir -p $out"]
}
```

Build from the project directory:

```bash
ncbuild build
```

The input is bind-mounted read-only inside the container at
`/ncbuild/store/<its own file or directory name>` — here
`/ncbuild/store/greeting.txt`. Read it there.

## Declare an absolute input

Use the absolute host path; it is mounted the same way:

```json
"inputs": ["/home/me/data/frames"]
```

The directory mounts at `/ncbuild/store/frames` in the container.

## Rules that bite

- A relative input must stay under the project root: `../outside.txt`
  fails with "escapes the project root".
- Two inputs with the same file or directory name collide on one mount
  point and are rejected; rename one of them.
- `~` is not expanded; write the path out or resolve it yourself.
- Data reached only through a symlink inside an input is not covered by
  the input hash; make such data a direct input (see
  [hashing](../reference/hashing.md)).

## Verify the mount

Log the mounts at debug level to see each resolved input and its
container path:

```bash
ncbuild build --debug
```

The log lines `Mounting input <host path> at /ncbuild/store/<name>`
appear before the image pull.
