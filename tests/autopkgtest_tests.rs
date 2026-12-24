use pretty_assertions::assert_eq;
use sigmaos_autopkgtest_lib::{
    dep8_exit_code, evaluate_stanza, parse_control, AutopkgtestError, StanzaAction, TestbedCaps,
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
