//! SigmaOS-autopkgtest — DEP-8 (`debian/tests/control`) parser and execution planner.
//!
//! Parses RFC822 test control stanzas, validates restrictions/architectures,
//! filters runnable tests, and computes standard DEP-8 exit codes.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeMap;

/// Errors raised when parsing or validating DEP-8 test control files.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AutopkgtestError {
    /// Stanza missing both `Tests` and `Test-Command`.
    #[error("stanza {0} must declare either Tests or Test-Command")]
    MissingTestEntry(usize),
    /// Unknown restriction token in `Restrictions`.
    #[error("unknown restriction '{0}'")]
    UnknownRestriction(String),
}

/// Known DEP-8 restrictions.
pub const KNOWN_RESTRICTIONS: &[&str] = &[
    "rw-build-tree",
    "breaks-testbed",
    "needs-root",
    "build-needed",
    "allow-stderr",
    "isolation-container",
    "isolation-machine",
    "needs-reboot",
    "needs-recommends",
    "flaky",
    "skippable",
    "skip-not-installable",
    "needs-internet",
];

/// Parsed DEP-8 test stanza.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestStanza {
    /// Named test scripts from `Tests:`.
    pub tests: Vec<String>,
    /// Inline shell command from `Test-Command:`.
    pub test_command: Option<String>,
    /// Package dependencies from `Depends:`.
    pub depends: Vec<String>,
    /// Restrictions from `Restrictions:`.
    pub restrictions: Vec<String>,
    /// Architecture filter from `Architecture:`.
    pub architectures: Vec<String>,
}

/// Execution capability profile of the testbed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestbedCaps {
    /// Host architecture (e.g. `amd64`, `arm64`).
    pub arch: String,
    /// Whether the testbed runs with root privileges.
    pub has_root: bool,
    /// Whether container/VM isolation is available.
    pub has_isolation_container: bool,
    /// Whether network access is permitted (offline CI = `false`).
    pub has_internet: bool,
}

/// Planned outcome for a stanza.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StanzaAction {
    /// Ready to execute.
    Run,
    /// Skipped with reason.
    Skip(String),
}

/// Parse a DEP-8 `debian/tests/control` document into stanzas.
pub fn parse_control(input: &str) -> Result<Vec<TestStanza>, AutopkgtestError> {
    let mut stanzas = Vec::new();
    let mut current: BTreeMap<String, String> = BTreeMap::new();
    let mut last_key: Option<String> = None;

    for raw_line in input.lines().chain(std::iter::once("")) {
        let line = raw_line.trim_end_matches('\r');
        if line.trim().is_empty() {
            if !current.is_empty() {
                stanzas.push(build_stanza(&current, stanzas.len() + 1)?);
                current.clear();
                last_key = None;
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some(ref k) = last_key {
                if let Some(v) = current.get_mut(k) {
                    v.push(' ');
                    v.push_str(line.trim());
                }
            }
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            current.insert(key.clone(), v.trim().to_string());
            last_key = Some(key);
        }
    }
    Ok(stanzas)
}

fn split_csv_or_ws(raw: &str) -> Vec<String> {
    raw.split(|c: char| c == ',' || c.is_whitespace())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn build_stanza(
    fields: &BTreeMap<String, String>,
    idx: usize,
) -> Result<TestStanza, AutopkgtestError> {
    let tests = fields
        .get("tests")
        .map(|s| split_csv_or_ws(s))
        .unwrap_or_default();
    let test_command = fields
        .get("test-command")
        .filter(|s| !s.is_empty())
        .cloned();
    if tests.is_empty() && test_command.is_none() {
        return Err(AutopkgtestError::MissingTestEntry(idx));
    }

    let depends = fields
        .get("depends")
        .map(|s| {
            s.split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();

    let restrictions = fields
        .get("restrictions")
        .map(|s| split_csv_or_ws(s))
        .unwrap_or_default();
    for r in &restrictions {
        if !KNOWN_RESTRICTIONS.contains(&r.as_str()) {
            return Err(AutopkgtestError::UnknownRestriction(r.clone()));
        }
    }

    let architectures = fields
        .get("architecture")
        .map(|s| split_csv_or_ws(s))
        .unwrap_or_default();

    Ok(TestStanza {
        tests,
        test_command,
        depends,
        restrictions,
        architectures,
    })
}

/// Evaluate whether a stanza should run or be skipped on `caps`.
pub fn evaluate_stanza(stanza: &TestStanza, caps: &TestbedCaps) -> StanzaAction {
    if !stanza.architectures.is_empty()
        && !stanza
            .architectures
            .iter()
            .any(|a| a == "any" || a == &caps.arch)
    {
        return StanzaAction::Skip(format!("arch mismatch ({})", caps.arch));
    }
    if stanza.restrictions.iter().any(|r| r == "needs-root") && !caps.has_root {
        return StanzaAction::Skip("requires root".to_string());
    }
    if stanza
        .restrictions
        .iter()
        .any(|r| r == "isolation-container")
        && !caps.has_isolation_container
    {
        return StanzaAction::Skip("requires isolation-container".to_string());
    }
    if stanza.restrictions.iter().any(|r| r == "needs-internet") && !caps.has_internet {
        return StanzaAction::Skip("offline testbed (needs-internet)".to_string());
    }
    StanzaAction::Run
}

/// Compute standard DEP-8 exit code: `0` (all ran), `2` (some skipped), `8` (none runnable).
pub fn dep8_exit_code(actions: &[StanzaAction]) -> u8 {
    if actions.is_empty() {
        return 8;
    }
    let ran = actions
        .iter()
        .filter(|a| matches!(a, StanzaAction::Run))
        .count();
    let skipped = actions.len() - ran;
    if ran == 0 {
        8
    } else if skipped > 0 {
        2
    } else {
        0
    }
}

/// Outcome of a single executed test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestResult {
    /// Test command exited successfully.
    Pass,
    /// Test command failed (non-zero exit or spawn error).
    Fail(String),
}

/// Record of one executed stanza/test pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRun {
    /// 1-based stanza index in the control file.
    pub stanza: usize,
    /// Test name (`Test-Command` or entry from `Tests:`).
    pub name: String,
    /// Execution outcome.
    pub result: TestResult,
}

/// Execute every runnable stanza. `tests_dir` prefixes named `Tests:`
/// entries; `Test-Command` stanzas run verbatim. `run` executes a shell
/// command string and returns `Ok(())` on success.
pub fn execute_stanzas<F>(
    stanzas: &[TestStanza],
    caps: &TestbedCaps,
    tests_dir: &std::path::Path,
    mut run: F,
) -> Vec<TestRun>
where
    F: FnMut(&str) -> Result<(), String>,
{
    let mut out = Vec::new();
    for (idx, stanza) in stanzas.iter().enumerate() {
        if !matches!(evaluate_stanza(stanza, caps), StanzaAction::Run) {
            continue;
        }
        if let Some(cmd) = &stanza.test_command {
            let result = run(cmd);
            out.push(TestRun {
                stanza: idx + 1,
                name: "test-command".to_string(),
                result: match result {
                    Ok(()) => TestResult::Pass,
                    Err(e) => TestResult::Fail(e),
                },
            });
        }
        for name in &stanza.tests {
            let cmd = format!("{}/{}", tests_dir.display(), name);
            let result = run(&cmd);
            out.push(TestRun {
                stanza: idx + 1,
                name: name.clone(),
                result: match result {
                    Ok(()) => TestResult::Pass,
                    Err(e) => TestResult::Fail(e),
                },
            });
        }
    }
    out
}
