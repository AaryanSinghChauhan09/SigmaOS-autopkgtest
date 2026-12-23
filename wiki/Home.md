# SigmaOS-autopkgtest

DEP-8 isolated package test runner and planner for SigmaOS.

## Architecture
- `src/lib.rs`: `parse_control`, `evaluate_stanza`, `dep8_exit_code`, restriction validation.
- `src/main.rs`: `sigmaos-autopkgtest` CLI (`--control`, `--arch`, `--root`, `--container`, `--json`).
- `tests/autopkgtest_tests.rs`: 2 AAA integration tests.
