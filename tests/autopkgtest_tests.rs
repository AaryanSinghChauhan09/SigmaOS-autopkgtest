use pretty_assertions::assert_eq;
use sigmaos_autopkgtest_lib::{
    dep8_exit_code, evaluate_stanza, execute_stanzas, parse_control, AutopkgtestError,
    StanzaAction, TestResult, TestbedCaps,
};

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
fn parse_control_rejects_unknown_restriction_aaa() {
    // Arrange
    let bad = "Tests: smoke\nRestrictions: magic-network\n";

    // Act
    let err = parse_control(bad).unwrap_err();

    // Assert
    assert_eq!(
        err,
        AutopkgtestError::UnknownRestriction("magic-network".to_string())
    );
}

#[test]
fn execute_stanzas_runs_runnable_and_skips_restricted_aaa() {
    // Arrange
    let control = "Tests: smoke\n\nTest-Command: echo hi\nRestrictions: needs-root\n";
    let stanzas = parse_control(control).unwrap();
    let caps = TestbedCaps {
        arch: "amd64".into(),
        has_root: false,
        has_isolation_container: false,
        has_internet: false,
    };
    let dir = std::path::Path::new("/tests");
    let mut seen: Vec<String> = Vec::new();

    // Act
    let runs = execute_stanzas(&stanzas, &caps, dir, |cmd| {
        seen.push(cmd.to_string());
        Ok(())
    });

    // Assert: stanza 1 runs smoke; stanza 2 skipped (needs-root, no root).
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].name, "smoke");
    assert_eq!(runs[0].stanza, 1);
    assert_eq!(seen, vec!["/tests/smoke".to_string()]);
}

#[test]
fn execute_stanzas_records_failures_aaa() {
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
}
