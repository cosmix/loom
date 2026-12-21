use super::*;

#[test]
fn a_pass_summary_is_one_line() {
    let verdict = ContractVerdict {
        id: "one".into(),
        failures: vec![],
        marker: None,
        output: None,
    };
    assert_eq!(verdict.failure_summary(), "contract 'one' passes");
}

struct Failing(&'static str, &'static str);
impl ProbeRunner for Failing {
    fn run(&self, _: &str, _: &Path) -> Result<ProbeRun> {
        Ok(ProbeRun::finished(self.0, self.1, Some(101)))
    }
}

#[test]
fn a_failing_contract_carries_the_runs_output() {
    let fx = super::tests::fixture_with(vec![]);
    let runner = Failing(
        include_str!("../../testrun/fixtures/cargo-test/one-fail.stdout"),
        include_str!("../../testrun/fixtures/cargo-test/one-fail.stderr"),
    );
    let error = super::tests::run_check(&fx, &runner)
        .unwrap_err()
        .to_string();
    assert!(error.contains("contract 'rejects-x' fails: `"));
    assert!(error.contains("deliberate failure"));
}

#[test]
fn the_completion_error_caps_all_output_at_the_budget() {
    let contracts = (0..6)
        .map(|i| ContractVerdict {
            id: i.to_string(),
            failures: vec!["failed".into()],
            marker: None,
            output: Some("x".repeat(3000)),
        })
        .collect();
    let error = ContractCheck {
        drift: vec![],
        contracts,
    }
    .into_result("s1")
    .unwrap_err()
    .to_string();
    assert_eq!(error.matches(OUTPUT_LABEL).count(), 1);
    assert!(error.contains("output of 5 more failing contracts omitted"));
}

#[test]
fn the_completion_error_fits_the_window_it_is_cut_to() {
    let excerpt = (0..50)
        .map(|i| format!("excerpt line {i:02} {}", "e".repeat(33)))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(excerpt.len(), 2_499);
    let contracts = (0..3)
        .map(|i| ContractVerdict {
            id: format!("c{i}"),
            failures: vec![format!("contract 'c{i}' fails: {}", "x".repeat(150))],
            marker: (i == 0).then_some("sandbox"),
            output: Some(excerpt.clone()),
        })
        .collect();
    let drift = (0..10)
        .map(|i| format!("src/frozen_{i}.rs changed: {}", "d".repeat(100)))
        .collect();
    let error = ContractCheck { drift, contracts }
        .into_result("s1")
        .unwrap_err()
        .to_string();

    // child_complete keeps head 2048 + tail 6016 bytes of `✗ contracts: <error>`.
    assert!(error.len() + 16 <= 2_048 + 6_016, "{} bytes", error.len());
    assert_eq!(error.matches("contract 'c0' fails").count(), 1);
    assert!(error.contains("failing contracts omitted"));
    let mut in_fence = false;
    let mut quoted = 0;
    for line in error.lines() {
        if line.starts_with("```text") {
            in_fence = true;
        } else if line == "```" {
            in_fence = false;
        } else if line.starts_with("excerpt line") {
            assert!(in_fence, "excerpt outside its fence: {line}");
            quoted += 1;
        }
    }
    assert!(!in_fence, "a fence is left open");
    assert!(quoted > 0 && quoted % 50 == 0, "blocks are whole: {quoted}");
}

#[test]
fn a_failure_text_that_leaves_no_room_drops_the_blocks_for_a_pointer() {
    let failures = (0..30)
        .map(|i| format!("failure {i:02}: {}", "f".repeat(240)))
        .collect();
    let error = ContractCheck {
        drift: vec![],
        contracts: vec![ContractVerdict {
            id: "a".into(),
            failures,
            marker: None,
            output: Some("excerpt line".into()),
        }],
    }
    .into_result("s1")
    .unwrap_err()
    .to_string();
    assert!(!error.contains(OUTPUT_LABEL));
    assert!(!error.contains("excerpt line"));
    assert!(error.contains("output of 1 failing contracts omitted"));
    assert!(error.contains("loom check s1 --contracts"));
}

#[test]
fn a_build_failure_carries_the_compiler_tail() {
    let fx = super::tests::fixture_with(vec![]);
    let runner = Failing(
        include_str!("../../testrun/fixtures/cargo-test/build-error.stdout"),
        include_str!("../../testrun/fixtures/cargo-test/build-error.stderr"),
    );
    let error = super::tests::run_check(&fx, &runner)
        .unwrap_err()
        .to_string();
    assert!(error.contains("this is a deliberate syntax error"));
    assert!(error.contains("could not compile"));
}

#[test]
fn a_passing_contract_has_no_output() {
    let fx = super::tests::fixture_with(vec![]);
    let result = findings_with(
        &fx.stage,
        &fx.work_dir,
        (&fx.worktree, &fx.worktree),
        &super::tests::Replay(super::tests::ONE_PASS),
        &[],
    )
    .unwrap();
    assert!(result.contracts[0].output.is_none());
}

#[test]
fn a_check_summary_is_the_failure_line_then_the_labelled_fenced_output() {
    let verdict = ContractVerdict {
        id: "one".into(),
        failures: vec!["failure".into()],
        marker: Some("sandbox"),
        output: Some("unsafe ` text".into()),
    };
    let summary = verdict.failure_summary();
    assert!(summary.starts_with("failure\nThe output names a restriction"));
    assert!(summary.contains(OUTPUT_LABEL));
    assert!(summary.ends_with("``"));
}

fn error_with_output(output: Option<String>, marker: Option<&'static str>) -> String {
    ContractCheck {
        drift: vec![],
        contracts: vec![ContractVerdict {
            id: "a".into(),
            failures: vec!["contract 'a' fails: exit 1".into()],
            marker,
            output,
        }],
    }
    .into_result("s1")
    .unwrap_err()
    .to_string()
}

#[test]
fn the_failure_text_is_the_same_with_a_kept_a_dropped_or_no_block() {
    for marker in [None, Some("sandbox")] {
        let kept = error_with_output(Some("line".into()), marker);
        let dropped = error_with_output(Some("x".repeat(6_000)), marker);
        let none = error_with_output(None, marker);
        assert!(kept.contains(OUTPUT_LABEL));
        assert!(dropped.contains("output of 1 failing contracts omitted"));
        assert!(!none.contains("omitted"));
        let head = without_output(&none);
        assert!(head.ends_with("  - contract 'a' fails: exit 1"), "{head}");
        assert_eq!(without_output(&kept), head);
        assert_eq!(without_output(&dropped), head);
    }
}

#[test]
fn the_output_span_ends_before_the_guidance_after_the_last_block() {
    let error = error_with_output(Some("line".into()), None);
    let span = output_span(&error).unwrap();
    assert!(error[span.start..].starts_with("contract 'a':\n"));
    assert!(
        error[..span.end].ends_with("```\n"),
        "{}",
        &error[..span.end]
    );
    assert!(error[span.end..].starts_with(&guidance("s1")));
    assert_eq!(output_span(&error_with_output(None, None)), None);
}
