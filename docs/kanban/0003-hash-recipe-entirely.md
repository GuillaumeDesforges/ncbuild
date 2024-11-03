# 0003 - Hash the recipe entirely

Status: Done

## Problem

The store path hash only covers `name` and `executable`: changing
`args` rebuilds into the same store path, silently reusing or
overwriting a stale output.

## Goal

Every recipe field participates in the hash, so any change to the
recipe yields a fresh store path.

## Proposed approach

- Hash the canonical JSON serialization of the whole recipe with
  SHA-256.
- serde_json serializes struct fields in declaration order, keeping
  the hash stable for a given recipe definition.

## Acceptance

- [x] Changing any recipe field changes the store path
- [x] The hash is stable across runs
