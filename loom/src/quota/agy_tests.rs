use super::*;

const NOW: i64 = 1_797_620_000;

fn usage(buckets: &str) -> String {
    format!(
        r#"{{"status":"SUCCESS","command":{{"data":{{"groups":[{{"buckets":[{buckets}]}}]}}}}}}"#
    )
}

#[test]
fn settle_usage_parses_an_exited_reading() {
    let text = usage(r#"{"id":"gemini-5h","remaining_fraction":0.5}"#);
    let quota = settle_usage(AgyRunEnd::Exited(Ok(text)), NOW)
        .unwrap()
        .expect("a reading");
    assert_eq!(quota.windows.len(), 1);
    assert_eq!(quota.windows[0].used_percent, 50.0);
}

#[test]
fn settle_usage_passes_an_exit_error_through() {
    let end = AgyRunEnd::Exited(Err(anyhow!("agy exited 1")));
    let error = settle_usage(end, NOW).unwrap_err();
    assert!(error.to_string().contains("agy exited 1"));
}

#[test]
fn settle_usage_names_the_deadline_on_a_timeout() {
    let end = AgyRunEnd::TimedOut {
        after: Duration::from_secs(30),
    };
    let error = settle_usage(end, NOW).unwrap_err();
    assert!(error.to_string().contains("30 s"), "{error}");
}

#[test]
fn settle_usage_treats_a_stop_as_no_reading() {
    assert!(settle_usage(AgyRunEnd::Stopped, NOW).unwrap().is_none());
}

#[test]
fn a_third_party_bucket_alone_yields_no_window() {
    let json = usage(r#"{"id":"3p-5h","window":"5h","remaining_fraction":0.1}"#);
    assert!(parse_usage(&json, NOW).unwrap().windows.is_empty());
}

#[test]
fn a_fraction_out_of_range_clamps() {
    let json = usage(
        r#"{"id":"gemini-5h","remaining_fraction":1.5},{"id":"gemini-weekly","remaining_fraction":-0.5}"#,
    );
    let quota = parse_usage(&json, NOW).unwrap();
    assert_eq!(quota.windows[0].used_percent, 0.0);
    assert_eq!(quota.windows[1].used_percent, 100.0);
}

#[test]
fn a_non_numeric_fraction_drops_only_that_window() {
    let json = usage(
        r#"{"id":"gemini-5h","remaining_fraction":"half"},{"id":"gemini-weekly","remaining_fraction":0.75}"#,
    );
    let quota = parse_usage(&json, NOW).unwrap();
    assert_eq!(quota.windows.len(), 1);
    assert_eq!(quota.windows[0].kind, WindowKind::SevenDay);
    assert_eq!(quota.windows[0].used_percent, 25.0);
}

#[test]
fn missing_groups_fail_and_empty_groups_are_empty() {
    assert!(parse_usage(r#"{"status":"SUCCESS"}"#, NOW).is_err());
    let empty = parse_usage(r#"{"command":{"data":{"groups":[]}}}"#, NOW).unwrap();
    assert!(empty.windows.is_empty());
}

#[test]
fn an_absent_status_is_accepted() {
    let json = r#"{"command":{"data":{"groups":[{"buckets":[{"id":"gemini-5h","remaining_fraction":1}]}]}}}"#;
    assert_eq!(parse_usage(json, NOW).unwrap().windows.len(), 1);
}
