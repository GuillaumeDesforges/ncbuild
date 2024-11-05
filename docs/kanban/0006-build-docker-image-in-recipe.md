# 0006 - Set the build Docker image in the recipe

Status: Done

## Problem

The build image (`bitnami/minideb`) is hardcoded in the CLI: recipes
cannot pick the environment they build in.

## Goal

`ncbuild.json` selects the image the build runs in.

## Proposed approach

- Add a `build_docker_image` field to the recipe, documented on the
  struct.
- Move the image pull into the builder, next to where the image is
  used. Skip the pull when the image already exists locally, and pass
  an explicit platform when pulling: an empty platform makes the
  daemon resolve every platform of the manifest list.
- Update `examples/hello` to set the image.

## Acceptance

- [x] A recipe can build within any image
- [x] The image participates in the recipe hash
