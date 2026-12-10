# 0014 - Document the CLI flags in the README

Status: In progress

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

- [ ] README documents `--debug` and `--keep-containers`
- [ ] No undocumented user-facing flags remain (grep `#[arg(long)]`)
