use super::*;
use tempfile::tempdir;

#[test]
fn subscription_plan_is_read_without_requiring_usage_response_metadata() {
    assert_eq!(
        extract_plan(r#"{"claudeAiOauth":{"subscriptionType":"max"}}"#),
        Some("max".into())
    );
    assert_eq!(
        extract_plan(r#"{"claudeAiOauth":{"subscriptionType":""}}"#),
        None
    );
    assert_eq!(extract_plan(r#"{"claudeAiOauth":{}}"#), None);
}

#[test]
fn renamed_tiers_report_their_current_offering_name() {
    let plan = |tier: &str| {
        extract_plan(&format!(
            r#"{{"claudeAiOauth":{{"subscriptionType":"max","rateLimitTier":"{tier}"}}}}"#
        ))
    };
    assert_eq!(plan("default_claude_max_20x"), Some("ultra".into()));
    assert_eq!(plan("default_claude_max_5x"), Some("max".into()));
    assert_eq!(
        extract_plan(r#"{"claudeAiOauth":{"subscriptionType":"ultra"}}"#),
        Some("ultra".into())
    );
}

#[test]
fn account_reads_token_and_plan_together() {
    let home = tempdir().unwrap();
    write_credentials(
        home.path(),
        r#"{"claudeAiOauth":{"accessToken":"test","subscriptionType":"max"}}"#,
    );
    let account = resolve_account(home.path(), || None).unwrap();
    assert_eq!(account.token, "test");
    assert_eq!(account.plan.as_deref(), Some("max"));
    assert_eq!(account.expires_at, None);
    assert!(!account.is_expired(i64::MAX));
}

/// Read an access token from the test credentials file with a stub Keychain lookup.
fn access_token(home: &Path) -> Result<String> {
    super::resolve_account(home, || None).map(|account| account.token)
}

fn write_credentials(home: &Path, body: &str) {
    let dir = home.join(".claude");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".credentials.json"), body).unwrap();
}

#[test]
fn keychain_argv_is_exact() {
    let (program, args) = keychain_argv();
    assert_eq!(program, "security");
    assert_eq!(args[0], "find-generic-password");
    assert_eq!(args[1], "-s");
    assert_eq!(args[2], "Claude Code-credentials");
    assert_eq!(args[3], "-w");
}

#[test]
fn a_token_present_in_the_credentials_file_is_returned() {
    let home = tempdir().unwrap();
    write_credentials(
        home.path(),
        r#"{"claudeAiOauth":{"accessToken":"sk-test-token"}}"#,
    );
    assert_eq!(access_token(home.path()).unwrap(), "sk-test-token");
}

#[test]
fn a_missing_credentials_file_is_an_error() {
    let home = tempdir().unwrap();
    assert!(access_token(home.path()).is_err());
}

#[test]
fn a_credentials_file_missing_the_access_token_key_is_an_error() {
    let home = tempdir().unwrap();
    write_credentials(home.path(), r#"{"claudeAiOauth":{"other":"value"}}"#);
    assert!(access_token(home.path()).is_err());
}

#[test]
fn a_credentials_file_with_the_wrong_shape_is_an_error() {
    let home = tempdir().unwrap();
    write_credentials(home.path(), r#"{"unrelated":true}"#);
    assert!(access_token(home.path()).is_err());
}

#[test]
fn a_credentials_file_with_an_empty_token_is_an_error() {
    let home = tempdir().unwrap();
    write_credentials(home.path(), r#"{"claudeAiOauth":{"accessToken":""}}"#);
    assert!(access_token(home.path()).is_err());
}

const FILE_CREDENTIALS: &str = r#"{"claudeAiOauth":{"accessToken":"sk-file-token"}}"#;
const KEYCHAIN_CREDENTIALS: &str = r#"{"claudeAiOauth":{"accessToken":"sk-keychain-token"}}"#;

#[test]
fn a_keychain_miss_falls_back_to_the_credentials_file() {
    let home = tempdir().unwrap();
    write_credentials(home.path(), FILE_CREDENTIALS);

    let token = resolve_account(home.path(), || None)
        .map(|account| account.token)
        .unwrap();

    assert_eq!(token, "sk-file-token");
}

#[test]
fn a_keychain_miss_still_reads_the_plan_from_the_file() {
    let home = tempdir().unwrap();
    write_credentials(
        home.path(),
        r#"{"claudeAiOauth":{"accessToken":"sk-file-token","subscriptionType":"max"}}"#,
    );

    let plan = resolve_account(home.path(), || None).unwrap().plan;

    assert_eq!(plan.as_deref(), Some("max"));
}

#[cfg(target_os = "macos")]
#[test]
fn a_keychain_token_wins_over_the_credentials_file() {
    let home = tempdir().unwrap();
    write_credentials(home.path(), FILE_CREDENTIALS);

    let token = resolve_account(home.path(), || Some(KEYCHAIN_CREDENTIALS.to_owned()))
        .map(|account| account.token)
        .unwrap();

    assert_eq!(token, "sk-keychain-token");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn the_keychain_is_not_consulted_off_macos() {
    let home = tempdir().unwrap();
    write_credentials(home.path(), FILE_CREDENTIALS);

    let token = resolve_account(home.path(), || Some(KEYCHAIN_CREDENTIALS.to_owned()))
        .map(|account| account.token)
        .unwrap();

    assert_eq!(token, "sk-file-token");
}

#[test]
fn the_error_never_carries_a_token() {
    let home = tempdir().unwrap();
    write_credentials(
        home.path(),
        r#"{"claudeAiOauth":{"accessToken":"","refreshToken":"sk-refresh-secret"}}"#,
    );

    let error = resolve_account(home.path(), || None)
        .map(|account| account.token)
        .unwrap_err();

    assert!(!format!("{error:#}").contains("sk-refresh-secret"));
}

#[test]
fn account_normalizes_expiry_and_expires_at_the_boundary() {
    let home = tempdir().unwrap();
    write_credentials(
        home.path(),
        r#"{"claudeAiOauth":{"accessToken":"invented","expiresAt":1700000000000}}"#,
    );
    let account = resolve_account(home.path(), || None).unwrap();
    assert_eq!(account.expires_at, Some(1_700_000_000));
    assert!(!account.is_expired(1_699_999_999));
    assert!(account.is_expired(1_700_000_000));
}

#[test]
fn non_numeric_expiry_is_unknown() {
    let home = tempdir().unwrap();
    write_credentials(
        home.path(),
        r#"{"claudeAiOauth":{"accessToken":"invented","expiresAt":"1700000000"}}"#,
    );
    let account = resolve_account(home.path(), || None).unwrap();
    assert_eq!(account.expires_at, None);
    assert!(!account.is_expired(i64::MAX));
}

#[test]
fn numeric_fractional_expiry_is_read() {
    let home = tempdir().unwrap();
    write_credentials(
        home.path(),
        r#"{"claudeAiOauth":{"accessToken":"invented","expiresAt":1700000000000.0}}"#,
    );
    let account = resolve_account(home.path(), || None).unwrap();
    assert_eq!(account.expires_at, Some(1_700_000_000));
}
