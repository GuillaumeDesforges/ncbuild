# 0001 - Build hello world

Status: Done

## Problem

There is no build system yet: nothing takes a declarative recipe and
produces output artifacts from a container build.

## Goal

`ncbuild build` reads an `ncbuild.json` recipe, runs the build in a
Docker container, copies the output to a store path and prints it.

## Proposed approach

- Recipe: name, executable, args.
- Builder creates a container from a fixed build image, sets `out=/out`,
  runs the executable, copies `/out` out of the container into
  `/tmp/ncbuild/`.
- Store path is `<hash>-<name>` so repeated builds land in the same
  place.

## Acceptance

- [x] Building `examples/hello` prints a store path containing
      `hello.txt`
- [x] The container is removed after the build
