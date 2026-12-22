use super::*;
use crate::plan_check::report::VerifyWarnings;

#[test]
fn baseline_warnings_count_toward_strict() {
    let warnings = VerifyWarnings {
        baseline: vec!["criterion passes on the untouched tree".to_string()],
        ..VerifyWarnings::default()
    };
    assert_eq!(warnings.total(), 1);
    assert!(should_fail(0, warnings.total(), true));
    assert!(!should_fail(0, warnings.total(), false));
    assert_eq!(warnings.sections()[3].0, "Baseline");
}

#[test]
fn consumers_is_the_last_bucket_and_counts_toward_total() {
    let warnings = VerifyWarnings {
        consumers: vec!["c".into()],
        ..Default::default()
    };
    assert_eq!(warnings.total(), 1);
    let sections = warnings.sections();
    assert_eq!(sections.len(), 5);
    assert_eq!(sections[3].0, "Baseline");
    assert_eq!(sections[4].0, "Consumers");
}
