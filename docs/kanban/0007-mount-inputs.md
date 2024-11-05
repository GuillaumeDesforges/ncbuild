# 0007 - Mount inputs

Status: Done

## Problem

The build can only read files baked into the image: recipes have no
way to read files from the project.

## Goal

A recipe can list input paths that the build reads, mounted
read-only.

## Proposed approach

- Add an `inputs` field to the recipe.
- Bind-mount each input at its own path, read-only.
- Run the build with `out` set to the final store path so the output
  can be copied straight out of the container.
- `--debug` and `--keep-containers` flags to inspect builds.

Note: inputs are mounted at their host paths, tying recipes to the
host layout — mounting them under a container store path is a TODO
in the README.

## Acceptance

- [x] A recipe with inputs can read them during the build
- [x] Inputs are read-only in the container
