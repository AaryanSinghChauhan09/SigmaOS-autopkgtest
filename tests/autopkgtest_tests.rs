use pretty_assertions::assert_eq;
use sigmaos_autopkgtest_lib::{
    dep8_exit_code, evaluate_stanza, execute_stanzas, execution_exit_code, parse_control,
    AutopkgtestError, StanzaAction, TestResult, TestbedCaps,
};
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn parse_control_and_evaluate_stanzas_aaa() {
    // Arrange
    let control = "\
Tests: smoke, cli-json
Depends: @, jq
Restrictions: allow-stderr

Test-Command: cargo test --offline
Depends: @builddeps@
Restrictions: needs-root, isolation-container
";
    let caps = TestbedCaps {
        arch: "amd64".to_string(),
        has_root: false,
        has_isolation_container: false,
        has_internet: false,
    };

    // Act
    let stanzas = parse_control(control).expect("valid control file");
    let actions: Vec<_> = stanzas.iter().map(|s| evaluate_stanza(s, &caps)).collect();

    // Assert
    assert_eq!(stanzas.len(), 2);
    assert_eq!(stanzas[0].tests, vec!["smoke", "cli-json"]);
    assert_eq!(actions[0], StanzaAction::Run);
    assert!(matches!(actions[1], StanzaAction::Skip(_)));
    assert_eq!(dep8_exit_code(&actions), 2);
}

#[test]
fn parse_control_rejects_unknown_restriction_and_traversal_aaa() {
    // Arrange
    let bad = "Tests: smoke\nRestrictions: magic-network\n";
    let traversal = "Tests: ../escape\n";

    // Act & Assert
    assert_eq!(
        parse_control(bad).unwrap_err(),
        AutopkgtestError::UnknownRestriction("magic-network".to_string())
    );
    assert!(matches!(
        parse_control(traversal),
        Err(AutopkgtestError::UnsafePath(_, 1))
    ));
}

#[test]
fn execute_stanzas_handles_flaky_and_skippable_aaa() {
    // Arrange
    let control = "\
Test-Command: exit 77
Restrictions: skippable

Test-Command: exit 1
Restrictions: flaky
";
    let stanzas = parse_control(control).unwrap();
    let caps = TestbedCaps {
        arch: "amd64".into(),
        has_root: false,
        has_isolation_container: false,
        has_internet: false,
    };

    // Act
    let runs = execute_stanzas(&stanzas, &caps, std::path::Path::new("."), |cmd| {
        if cmd.contains("77") {
            Err("exit 77".to_string())
        } else {
            Err("exit 1".to_string())
        }
    });

    // Assert
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].result, TestResult::Skipped);
    assert!(matches!(runs[1].result, TestResult::FlakyFail(_)));
    assert_eq!(execution_exit_code(&runs, 0), 2);
}

#[test]
fn execute_stanzas_records_failures_with_dep8_exit_4_aaa() {
    // Arrange
    let stanzas = parse_control("Test-Command: false\n").unwrap();
    let caps = TestbedCaps {
        arch: "amd64".into(),
        has_root: true,
        has_isolation_container: true,
        has_internet: true,
    };

    // Act
    let runs = execute_stanzas(&stanzas, &caps, std::path::Path::new("."), |_| {
        Err("exit 1".to_string())
    });

    // Assert
    assert_eq!(runs.len(), 1);
    assert!(matches!(runs[0].result, TestResult::Fail(_)));
    assert_eq!(execution_exit_code(&runs, 0), 4);
}

#[test]
fn cli_execute_real_command_and_json_summary_aaa() {
    // Arrange
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let ctrl = std::env::temp_dir().join(format!("sigmaos-dep8-{nanos}.control"));
    fs::write(
        &ctrl,
        "Test-Command: test -n \"$AUTOPKGTEST_TMP\"\nRestrictions: allow-stderr\n",
    )
    .unwrap();
    let bin = env!("CARGO_BIN_EXE_sigmaos-autopkgtest");

    // Act
    let out = Command::new(bin)
        .args(["--control", ctrl.to_str().unwrap(), "--execute", "--json"])
        .output()
        .unwrap();
    fs::remove_file(&ctrl).unwrap();

    // Assert
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"passed\":1"));
    assert!(stdout.contains("\"exit_code\":0"));
}
