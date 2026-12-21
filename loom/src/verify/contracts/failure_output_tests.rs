use super::*;

#[test]
fn blank_output_has_no_excerpt() {
    assert!(failure_excerpt(None, &ProbeRun::finished("", "", Some(1))).is_none());
}

#[test]
fn a_libtest_failure_keeps_the_named_tests_section() {
    let run = ProbeRun::finished(
        include_str!("../../testrun/fixtures/cargo-test/one-fail.stdout"),
        include_str!("../../testrun/fixtures/cargo-test/one-fail.stderr"),
        Some(101),
    );
    let excerpt = failure_excerpt(crate::testrun::registry::by_name("cargo-test"), &run).unwrap();
    for value in ["tests::beta_fails", "deliberate failure", "left: 4"] {
        assert!(excerpt.contains(value));
    }
}

#[test]
fn a_failing_section_far_from_the_end_is_kept() {
    let noise = (0..120)
        .map(|i| format!("noise line {i}\n"))
        .collect::<String>();
    let run = ProbeRun::finished(
        format!(
            "{}{noise}",
            include_str!("../../testrun/fixtures/cargo-test/one-fail.stdout")
        ),
        "",
        Some(101),
    );
    let excerpt = failure_excerpt(crate::testrun::registry::by_name("cargo-test"), &run).unwrap();
    assert!(excerpt.contains("deliberate failure"));
    assert!(!excerpt.contains("noise line 119"));
}

#[test]
fn no_adapter_gets_the_tail_of_both_streams() {
    let stdout = (0..300)
        .map(|i| format!("stdout line {i}\n"))
        .collect::<String>();
    let run = ProbeRun::finished(stdout, "first stderr\nsecond stderr", Some(1));
    let excerpt = failure_excerpt(None, &run).unwrap();
    assert!(excerpt.starts_with("[earlier output cut]"));
    assert!(!excerpt.contains("stdout line 0\n"));
    assert!(excerpt.contains("first stderr\nsecond stderr"));
}

#[test]
fn escape_sequences_and_controls_are_removed() {
    let run = ProbeRun::finished("\x1b[31mred\x1b[0m\0\ttext\nnext", "", Some(1));
    let excerpt = failure_excerpt(None, &run).unwrap();
    assert_eq!(excerpt, "red\ttext\nnext");
}

#[test]
fn a_huge_line_is_cut_and_the_excerpt_stays_bounded() {
    let run = ProbeRun::finished(
        format!("{}é{}", "x".repeat(499), "x".repeat(1_000_000)),
        "",
        Some(1),
    );
    let excerpt = failure_excerpt(None, &run).unwrap();
    assert!(excerpt.len() <= EXCERPT_MAX_BYTES + 64);
    assert!(excerpt.ends_with('…'));
}

#[test]
fn a_cached_run_has_no_excerpt() {
    let mut run = ProbeRun::finished("failure", "", Some(1));
    run.cached = Some(crate::verify::criteria::CachedRun {
        tests_executed: Some(1),
        passed: None,
    });
    assert!(failure_excerpt(None, &run).is_none());
}

#[test]
fn a_runner_without_failed_test_names_gets_the_tail() {
    let run = ProbeRun::finished("collection error\nmissing dependency", "", Some(1));
    let excerpt = failure_excerpt(crate::testrun::registry::by_name("pytest"), &run).unwrap();
    assert!(excerpt.ends_with("missing dependency"));
}

#[test]
fn overlapping_windows_merge() {
    let run = ProbeRun::finished(
        "test tests::one_fails ... FAILED\nshared line\ntest tests::two_fails ... FAILED\nend",
        "",
        Some(101),
    );
    let excerpt = failure_excerpt(crate::testrun::registry::by_name("cargo-test"), &run).unwrap();
    assert_eq!(excerpt.matches("shared line").count(), 1);
}

#[test]
fn each_adapter_that_names_failed_tests_keeps_its_failure() {
    let fixtures = [
        (
            "cargo-test",
            include_str!("../../testrun/fixtures/cargo-test/one-fail.stdout"),
            include_str!("../../testrun/fixtures/cargo-test/one-fail.stderr"),
            "left: 4",
        ),
        (
            "go-test",
            include_str!("../../testrun/fixtures/go-test/one-fail.stdout"),
            include_str!("../../testrun/fixtures/go-test/one-fail.stderr"),
            "Add(2, 2) = 4",
        ),
        (
            "pytest",
            include_str!("../../testrun/fixtures/pytest/one-fail.stdout"),
            include_str!("../../testrun/fixtures/pytest/one-fail.stderr"),
            "AssertionError: deliberate failure",
        ),
        (
            "jest",
            include_str!("../../testrun/fixtures/jest/one-fail.stdout"),
            include_str!("../../testrun/fixtures/jest/one-fail.stderr"),
            "Received: 4",
        ),
    ];
    let noise = (0..120)
        .map(|i| format!("noise line {i}\n"))
        .collect::<String>();
    for (adapter, stdout, stderr, expected) in fixtures {
        let run = ProbeRun::finished(
            format!("{stdout}\n{noise}"),
            format!("{stderr}\n{noise}"),
            Some(1),
        );
        assert!(
            failure_excerpt(crate::testrun::registry::by_name(adapter), &run)
                .unwrap()
                .contains(expected),
            "{adapter}"
        );
    }
}
