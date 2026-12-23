# SigmaOS-autopkgtest

DEP-8 (`debian/tests/control`) parser and isolated test execution planner for SigmaOS.

- Parses RFC822 `debian/tests/control` stanzas (`Tests:`, `Test-Command:`, `Depends:`, `Restrictions:`, `Architecture:`).
- Evaluates host capabilities (`--arch`, `--root`, `--container`) and computes standard DEP-8 exit codes (`0`, `2`, `8`, `12`).
- `#![forbid(unsafe_code)]`, `GPL-3.0-or-later`.
