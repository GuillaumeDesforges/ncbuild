# 0019 - Publish the docs on GitHub Pages

Status: Done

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

- [x] `mkdocs build --strict` passes locally; CI runs the same
  command once this branch reaches `main` (not yet run: CI has
  never executed this workflow)
- [x] The workflow to deploy on pushes that touch the docs is in
  place and validated (YAML parses; build steps are exactly what
  CI will run); the first actual deployment happens when the
  orchestrator merges to `main` and enables Pages
- [x] The built site includes the four quadrants and the kanban
- [x] No broken links in the built site

## Result

Published via four pieces:

- `mkdocs.yml` at the repo root: Material theme with the default
  feature set (nav, search, syntax highlighting) — no extra
  plugins. `site_name: ncbuild`,
  `site_url: https://guillaumedesforges.github.io/ncbuild/`,
  `repo_url: https://github.com/GuillaumeDesforges/ncbuild`,
  `docs_dir: docs`. The nav lists every page explicitly (Home,
  Tutorial, How-to guides, Reference, Explanation, Kanban) with
  readable titles; strict mode requires all pages to be in the nav,
  so the twenty kanban issue files are listed individually.
- `docs/index.md`: the site home — README's opening pitch, links to
  the four quadrants and the kanban board. The README keeps its role
  as repository landing page and gained one line linking to the
  published site.
- `.github/workflows/docs.yml`: triggers on pushes to `main` that
  touch `docs/**`, `mkdocs.yml`, or the workflow itself, plus
  `workflow_dispatch`. Installs `mkdocs-material==9.6.14` (pinned;
  9.6.x is the stable line — newer 9.7.x releases print a
  deprecation banner about MkDocs 2.0), builds with
  `mkdocs build --strict` so broken links fail CI, then
  `upload-pages-artifact` + `deploy-pages`. Permissions
  `contents: read`, `pages: write`, `id-token: write`. Actions:
  `checkout@v5`, `configure-pages@v5`, `setup-python@v5`,
  `upload-pages-artifact@v3`, `deploy-pages@v4`.
- Link hygiene: a scan of all 118 relative links in `docs/` found
  none pointing outside `docs/` — every relative link is between
  doc pages (anchors included), so no link needed converting to an
  absolute GitHub URL. `site/` (the build output) is gitignored.

Verification: the workflow YAML parses (checked with PyYAML; the
"Build the site (strict: broken links fail)" step name is quoted —
a plain scalar with ": " would break the file). `mkdocs build
--strict` passes with zero warnings and exit 0 on both the pinned
CI version (mkdocs-material 9.6.14 + mkdocs 1.6.1, exercised in a
local venv) and the nix version (Material 9.7.6 via
`python3Packages.mkdocs-material`; identical behavior here, and
9.7.x only adds a console notice about MkDocs 2.0 — the config uses
no 9.7-specific features). The built site has a working index,
every nav entry resolves, and the kanban pages are present.
`cargo test`: 114 passed, 0 failed.

Left to the orchestrator: push the branch to `main`, enable Pages
with `build_type=workflow`, and watch the first workflow run prove
the deployment — the deployment plan above is not part of this
slice, and nothing has been deployed yet.
