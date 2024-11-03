# 0002 - Nix build

Status: Done

## Problem

The tool has no reproducible packaging: building it requires a local
Rust toolchain set up by hand.

## Goal

`nix build` produces a working `ncbuild` binary.

## Proposed approach

- Add `default.nix` using `rustPlatform.buildRustPackage` with the
  locked dependencies.
- Ignore the `result` symlink in git.

## Acceptance

- [x] `nix build` produces a `ncbuild` binary that runs
