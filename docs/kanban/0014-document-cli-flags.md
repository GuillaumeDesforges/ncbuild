# 0014 - Document the CLI flags in the README

Status: Done

## Problem

`ncbuild build` accepts `--debug` and `--keep-containers` (see
`cli/mod.rs`), but the README documents neither. Users cannot discover
the escape hatches: `--debug` raises log verbosity (default info),
`--keep-containers` preserves the failed build's container for
inspection. Issue 0009's approach already assumes `--keep-containers`
as the way to inspect the mounted layout, so the flag should be
documented before that issue leans on it.

## Goal

The README documents every user-facing `ncbuild build` flag.

## Proposed approach

- Add a short "CLI" section (or extend Usage) listing `--debug` and
  `--keep-containers` with one line each.

## Acceptance

- [x] README documents `--debug` and `--keep-containers`
- [x] No undocumented user-facing flags remain (grep `#[arg(long)]`)

## Result

Docs-only slice. Added a "CLI" section to the README between Usage
and Runners, documenting `--debug` (log at debug level, default info)
and `--keep-containers` (keep the failed build's container, ncbuild
logs the container ID). Grep for `#[arg(long)]` and clap subcommands
confirms these are the only user-facing flags (`ncbuild build` is the
only subcommand), so no code change was needed. cargo test: 24
passed.
