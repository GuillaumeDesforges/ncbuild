# ncbuild kanban

Issues live in this directory, one file per issue, named `$id-$slug.md`
(e.g. `0001-build-hello-world.md`). When work moves, update the
`Status:` line in the issue file and move its entry between the columns
below. New issues take the next free id.

## Next up

(none)

## In progress

(none)

## Backlog

- [ ] [0017 - Review leftovers: container label, test portability, shared test env lock](0017-review-leftovers.md)

## Done

- [x] [0001 - Build hello world](0001-build-hello-world.md)
- [x] [0002 - Nix build](0002-nix-build.md)
- [x] [0003 - Hash the recipe entirely](0003-hash-recipe-entirely.md)
- [x] [0004 - Update TODOs](0004-update-todos.md)
- [x] [0005 - Integration test](0005-integration-test.md)
- [x] [0006 - Set the build Docker image in the recipe](0006-build-docker-image-in-recipe.md)
- [x] [0007 - Mount inputs](0007-mount-inputs.md)
- [x] [0008 - Let a project decide which OCI runner to use](0008-configurable-oci-runner.md)
- [x] [0009 - Mount or copy inputs into the container store](0009-mount-inputs-into-container-store.md)
- [x] [0010 - Relative input paths](0010-relative-input-paths.md)
- [x] [0011 - Content-addressed store paths](0011-content-addressed-store-hash.md)
- [x] [0012 - Schedule the build graph](0012-build-graph-scheduling.md)
- [x] [0013 - Configurable and persistent store location](0013-configurable-store-location.md)
- [x] [0014 - Document the CLI flags in the README](0014-document-cli-flags.md)
- [x] [0015 - Remote runner endpoints (ssh, tcp)](0015-remote-runner-endpoints.md)
- [x] [0016 - Support non-default Colima profiles](0016-colima-non-default-profiles.md)
- [x] [0018 - Diataxis documentation structure](0018-diataxis-docs.md)
- [x] [0019 - Publish the docs on GitHub Pages](0019-github-pages.md)

## Issue template

```markdown
# $id - $title

Status: Backlog | Next up | In progress | Done

## Problem

What is wrong today, and where in the code.

## Goal

The user-visible outcome.

## Proposed approach

Concrete steps, files to touch, open design questions.

## Acceptance

- [ ] Verifiable criteria.
```
