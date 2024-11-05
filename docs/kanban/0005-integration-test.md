# 0005 - Integration test

Status: Done

## Problem

Nothing verifies that a build produces the expected artifact end to
end; regressions in the builder would go unnoticed.

## Goal

One command builds `examples/hello` and checks the output content.

## Proposed approach

- `tests/build_hello.sh` builds the binary, runs `ncbuild build` in
  `examples/hello`, and compares `hello.txt` with the expected
  content.

## Acceptance

- [x] The script passes on a machine with Docker
- [x] It fails when the output is missing or wrong
