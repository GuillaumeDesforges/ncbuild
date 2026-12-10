# 0012 - Schedule the build graph

Status: In progress

## Problem

From the README TODO: "schedule build graph".

A project is currently a single recipe: `cli/build.rs` loads one
`ncbuild.json` and builds it. Recipes cannot depend on other recipes, and
there is no way to build several targets or run independent builds in
parallel. `Store` and the content-addressed output paths
(`hash-name`) already look like the pieces of a build graph, but
nothing schedules them.

## Goal

A project can declare multiple recipes with dependencies between them,
and `ncbuild build` schedules the graph: correct topological order,
independent recipes built in parallel, each recipe's inputs pulled from
the store outputs of its dependencies.

## Proposed approach

- Extend the recipe format to declare dependencies, e.g. a recipe field
  `"inputs": [{"recipe": "hello"}]` or a project-level `ncbuild.json`
  holding a list of recipes.
- Topologically sort recipes; detect and reject cycles with a clear
  error naming the cycle.
- Schedule with a bounded worker pool (tokio tasks + semaphore), so the
  number of concurrent containers is capped.
- Wire dependency outputs into consumer builds via the store (depends on
  0002 for how inputs reach the container).
- A recipe whose output is already in the store with a matching hash is
  skipped (the hash-based cache already gives the keying).

## Open questions

- Single file with all recipes, or one file per recipe plus a manifest?
- CLI target selection (`ncbuild build hello`) and transitive rebuild?
- Persist build status across runs?

## Acceptance

- [ ] Recipes can depend on other recipes
- [ ] Dependency order is respected; cycles are rejected
- [ ] Independent recipes run concurrently (bounded)
- [ ] Unchanged recipes are not rebuilt (cache hit by hash)
