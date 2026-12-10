# 0019 - Publish the docs on GitHub Pages

Status: In progress

## Problem

The Diataxis docs (0018) live only in the repository. There is no
published site: readers must clone or browse GitHub to read them, and
the markdown renders without navigation or search.

## Goal

The documentation is published at
`https://guillaumedesforges.github.io/ncbuild/` — built with MkDocs
Material from `docs/` (Diataxis quadrants and the kanban board),
deployed by a GitHub Actions workflow on every push to `main` that
touches the docs.

## Proposed approach

- `mkdocs.yml` at the repository root: Material theme, site metadata,
  a nav mirroring the quadrants (Tutorial, How-to guides, Reference,
  Explanation, Kanban), `docs_dir: docs`.
- A site landing page `docs/index.md` (the published home); the
  repository README keeps its role and links to the published site.
- `.github/workflows/docs.yml`: on push to `main` (paths: `docs/**`,
  `mkdocs.yml`, the workflow itself) and on `workflow_dispatch`:
  build with `mkdocs build --strict` (broken links fail the build),
  upload the artifact, deploy with `actions/deploy-pages`. Permissions
  `contents: read`, `pages: write`, `id-token: write`.
- Links from doc pages to repository files outside `docs/` (source
  code, examples, tests) must be absolute GitHub URLs so the site
  build stays strict-clean.
- Local verification with `mkdocs build --strict` before pushing.

## Deployment plan (orchestrator, after the slice merges)

- Force-push local `main` over the remote `main` (the old Go
  prototype, an unrelated history; user-approved).
- Enable Pages with `build_type=workflow` via the GitHub API.
- Watch the workflow run and verify the site responds.

## Acceptance

- [ ] `mkdocs build --strict` passes locally and in CI
- [ ] The workflow deploys the site on pushes that touch the docs
- [ ] The published site includes the four quadrants and the kanban
- [ ] No broken links in the built site
