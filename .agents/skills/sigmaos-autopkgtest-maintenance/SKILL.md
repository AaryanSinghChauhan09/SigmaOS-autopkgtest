---
name: sigmaos-autopkgtest-maintenance
description: Maintenance rules, current status, competitor gap analysis, and verification gates for SigmaOS-autopkgtest.
---

# SigmaOS-autopkgtest — Component Maintenance Skill

Use this skill whenever modifying `SigmaOS-autopkgtest` code, tests, manifests, or documentation.

## 1. Component Identity

| Field | Value |
|-------|-------|
| **Name** | `SigmaOS-autopkgtest` |
| **Kebab** | `autopkgtest` |
| **Description** | DEP-8 isolated package test runner |
| **Version** | 0.1.0 |
| **Kind** | component |
| **Category** | Package Management |
| **Language** | rust |
| **License** | GPL-3.0-or-later |
| **Tier** | Tier 2 |
| **Provides** | autopkgtest, dep8-runner |
| **Depends on** | None declared |

## 2. Current Status

- **Working State:** Implemented — see `src/lib.rs` + `src/main.rs`; domain logic is real, not scaffold.
- **Maturity:** Beta
- **Test Evidence:** 4 AAA tests (DEP-8 parse/evaluate, execute_stanzas pass+fail paths); fmt/clippy clean.
- **Next Milestone:** Real package-manager backends and chroot/container isolation backends
- **CI Workflows:** see `.github/workflows/`
- **Git State:** `main`, pushed to origin.

## 3. Rules & Guidelines

### 3.1 Non-Negotiable Directives (all SigmaOS repos)

- **SigmaOS Identity Only:** No upstream distro names, trademarks, or project references in shipped code, CLI output, comments, or UI strings. Internal skills and gap matrices may name competitors for benchmarking only.
- **No Demo, No Stub:** Every scaffold, `todo!()`, `unimplemented!()`, or dummy output must be real, tested, production-ready code before the work is considered done.
- **No Unsafe Code:** Rust crates enforce `#![forbid(unsafe_code)]` at the crate root. Exceptions only for kernel/driver/FFI crates with explicit, justified, reviewed `unsafe` blocks.
- **GPL-3.0-or-later:** All SigmaOS components carry `GPL-3.0-or-later`. Never introduce an incompatible license or strip license headers.
- **Zero Hardcoded Secrets:** No API keys, tokens, passwords, or private keys in source, configuration files, or logs.

### 3.2 Component-Specific Rules

- **DEP-8 fidelity:** stanza fields (`Tests`, `Depends`, `Restrictions`, `Features`) parse per Debian policy; unknown fields are preserved, not dropped.
- **Isolation honesty:** test execution must run in an isolated backend (chroot/container); never run package tests against the host rootfs.
- **Failure paths:** a failing stanza must produce a structured result (exit code + log path), not a panic.

### 3.3 Build & Test Commands

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

Gates are offline-safe. AAA pattern mandatory for new tests; failure/malformed-input paths must be covered.

### 3.4 Competitor Gap Analysis

| Capability | Reference (Debian autopkgtest, piuparts, Debian CI (debci)) | SigmaOS-autopkgtest |
|---|---|---|
| DEP-8 parse/evaluate | autopkgtest | implemented | 4 AAA tests |
| Stanza execution | schroot/lxc backend | partial | execute_stanzas pass+fail covered; real backend pending |
| Result reporting | autopkgtest JSON | missing | structured results next |

### 3.5 Security & Documentation Notes

- Fail-fast errors; no silent fallback to insecure defaults.
- Destructive operations default to dry-run where applicable.
- Docs live in `README.md` + GitHub Wiki; keep `docs/` minimal.

## 4. Verification Checklist Before Commit

- [ ] `cargo fmt --all -- --check` clean
- [ ] `cargo clippy --all-targets --all-features -- -D warnings` clean
- [ ] `cargo test` green (AAA tests for every new path)
- [ ] `COMPONENT.toml` maturity/test_evidence updated
- [ ] `STATUS.md` / `AI-AGENT-STATUS.md` regenerated
- [ ] Commit on `main`, push `origin main`
