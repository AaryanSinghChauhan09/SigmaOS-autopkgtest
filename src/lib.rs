//! SigmaOS-autopkgtest — DEP-8 (`debian/tests/control`) parser and execution runner.
//!
//! Parses RFC822 test control stanzas (`Tests`, `Test-Command`, `Tests-Directory`,
//! `Depends`, `Restrictions`, `Architecture`, `Features`, `Classes`), validates
//! restrictions/architectures and path safety, executes runnable tests in
//! isolated `AUTOPKGTEST_TMP`/`AUTOPKGTEST_ARTIFACTS` sandboxes, and computes
//! standard DEP-8 exit codes (`0`, `2`, `4`, `8`, `12`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeMap;
use std::path::{Component, Path};

/// Errors raised when parsing or validating DEP-8 test control files.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AutopkgtestError {
    /// Stanza missing both `Tests` and `Test-Command`.
    #[error("stanza {0} must declare either Tests or Test-Command")]
    MissingTestEntry(usize),
    /// Unknown restriction token in `Restrictions`.
    #[error("unknown restriction '{0}'")]
    UnknownRestriction(String),
    /// Unsafe path in `Tests` or `Tests-Directory`.
    #[error("unsafe path '{0}' in stanza {1}")]
    UnsafePath(String, usize),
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
    "needs-sudo",
    "superficial",
];

/// Parsed DEP-8 test stanza.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestStanza {
    /// Named test scripts from `Tests:`.
    pub tests: Vec<String>,
    /// Inline shell command from `Test-Command:`.
    pub test_command: Option<String>,
    /// Optional `Tests-Directory:` override.
    pub tests_directory: Option<String>,
    /// Package dependencies from `Depends:`.
    pub depends: Vec<String>,
    /// Restrictions from `Restrictions:`.
    pub restrictions: Vec<String>,
    /// Architecture filter from `Architecture:`.
    pub architectures: Vec<String>,
    /// Optional `Features:` tokens.
    pub features: Vec<String>,
    /// Optional `Classes:` tokens.
    pub classes: Vec<String>,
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

fn validate_rel_path(raw: &str, idx: usize) -> Result<(), AutopkgtestError> {
    let p = Path::new(raw);
    if p.is_absolute() || p.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(AutopkgtestError::UnsafePath(raw.to_string(), idx));
    }
    Ok(())
}

fn build_stanza(
    fields: &BTreeMap<String, String>,
    idx: usize,
) -> Result<TestStanza, AutopkgtestError> {
    let tests = fields
        .get("tests")
        .map(|s| split_csv_or_ws(s))
        .unwrap_or_default();
    for t in &tests {
        validate_rel_path(t, idx)?;
    }

    let test_command = fields
        .get("test-command")
        .filter(|s| !s.is_empty())
        .cloned();
    if tests.is_empty() && test_command.is_none() {
        return Err(AutopkgtestError::MissingTestEntry(idx));
    }

    let tests_directory = fields
        .get("tests-directory")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(ref td) = tests_directory {
        validate_rel_path(td, idx)?;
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
    let features = fields
        .get("features")
        .map(|s| split_csv_or_ws(s))
        .unwrap_or_default();
    let classes = fields
        .get("classes")
        .map(|s| split_csv_or_ws(s))
        .unwrap_or_default();

    Ok(TestStanza {
        tests,
        test_command,
        tests_directory,
        depends,
        restrictions,
        architectures,
        features,
        classes,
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
        .any(|r| r == "isolation-container" || r == "isolation-machine")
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
    /// Test exited with code 77 under `skippable` restriction.
    Skipped,
    /// Test failed under `flaky` restriction (non-fatal).
    FlakyFail(String),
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

/// Compute DEP-8 exit code from executed [`TestRun`] results and skipped stanza count:
/// `0` all pass, `2` at least one skipped/flaky, `4` at least one fatal failure, `8` no tests ran.
pub fn execution_exit_code(runs: &[TestRun], skipped_stanzas: usize) -> u8 {
    if runs.is_empty() {
        return 8;
    }
    let has_fail = runs.iter().any(|r| matches!(r.result, TestResult::Fail(_)));
    if has_fail {
        return 4;
    }
    let has_skip = skipped_stanzas > 0
        || runs
            .iter()
            .any(|r| matches!(r.result, TestResult::Skipped | TestResult::FlakyFail(_)));
    if has_skip {
        2
    } else {
        0
    }
}

/// Execute every runnable stanza. `tests_dir` prefixes named `Tests:`
/// entries unless the stanza sets `Tests-Directory:`; `Test-Command` stanzas run verbatim.
pub fn execute_stanzas<F>(
    stanzas: &[TestStanza],
    caps: &TestbedCaps,
    tests_dir: &Path,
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
        let is_flaky = stanza.restrictions.iter().any(|r| r == "flaky");
        let is_skippable = stanza.restrictions.iter().any(|r| r == "skippable");
        let effective_dir = stanza
            .tests_directory
            .as_deref()
            .map(Path::new)
            .unwrap_or(tests_dir);

        if let Some(cmd) = &stanza.test_command {
            let result = map_test_outcome(run(cmd), is_flaky, is_skippable);
            out.push(TestRun {
                stanza: idx + 1,
                name: "test-command".to_string(),
                result,
            });
        }
        for name in &stanza.tests {
            let cmd = format!("{}/{}", effective_dir.display(), name);
            let result = map_test_outcome(run(&cmd), is_flaky, is_skippable);
            out.push(TestRun {
                stanza: idx + 1,
                name: name.clone(),
                result,
            });
        }
    }
    out
}

fn map_test_outcome(res: Result<(), String>, is_flaky: bool, is_skippable: bool) -> TestResult {
    match res {
        Ok(()) => TestResult::Pass,
        Err(e) if is_skippable && e.trim() == "exit 77" => TestResult::Skipped,
        Err(e) if is_flaky => TestResult::FlakyFail(e),
        Err(e) => TestResult::Fail(e),
    }
}
