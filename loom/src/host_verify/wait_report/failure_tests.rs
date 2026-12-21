//! Tests for failure output formatting and terminal-control neutralization.

use std::time::Duration;

use super::super::finished_text;
use crate::host_verify::excerpt::REPORT_EXCERPT_BUDGET_BYTES;
use crate::host_verify::store::{save_criterion_log, save_current};
use crate::host_verify::tests_wait::{fixture, result, OLD_JOB, STAGE};
use crate::host_verify::{CriterionOutcome, JobState};
use crate::verify::contracts::completion::{guidance, OUTPUT_LABEL};

fn failing_outcome(label: &str, summary: &str, log: Option<String>) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed: false,
        summary: summary.to_string(),
        log,
        duration_ms: None,
        origin: None,
    }
}

#[test]
fn an_escape_sequence_in_a_criterion_log_is_neutralized() {
    let fx = fixture();
    let job = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    save_current(&fx.work_dir, &job).unwrap();
    let log_bytes = b"\x1b[31mred\x1b[0m\n\x1b]52;c;ZXZpbA==\x07\n";
    let log = save_criterion_log(&fx.work_dir, STAGE, OLD_JOB, "acceptance-0", log_bytes).unwrap();
    let summary =
        "  \u{2717} FAILED [criterion 0]: echo test\n    exit code: 1\n    \u{1b}[31mhead";
    let outcomes = vec![failing_outcome("acceptance-0", summary, Some(log))];
    let res = result(&job, outcomes);

    let text = finished_text(
        &fx.site(Duration::ZERO, false),
        "abcdef123456",
        &job,
        Some(&res),
    )
    .unwrap();

    assert!(!text.contains('\u{1b}'), "no ESC byte:\n{text:?}");
    assert!(!text.contains('\u{7}'), "no BEL byte:\n{text:?}");
    assert!(text.contains("red"), "keeps visible output:\n{text}");
    assert!(
        text.contains('\u{FFFD}'),
        "replaces control bytes with U+FFFD:\n{text:?}"
    );
}

#[test]
fn contract_output_blocks_are_charged_against_the_report_budget() {
    let fx = fixture();
    let job = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    save_current(&fx.work_dir, &job).unwrap();
    let mut outcomes = Vec::new();
    for i in 0..8 {
        let summary = format!(
            "contract 'x{i}' fails: exit 1\n{OUTPUT_LABEL}\n```text\n{}\n```",
            "o".repeat(3_080)
        );
        outcomes.push(failing_outcome(&format!("contract:x{i}"), &summary, None));
    }
    for i in 0..3 {
        let name = format!("acceptance-{i}");
        let log = save_criterion_log(&fx.work_dir, STAGE, OLD_JOB, &name, &[b'a'; 8 * 1024]);
        let summary = format!("  \u{2717} FAILED [criterion {i}]: echo test\n    exit code: 1");
        outcomes.push(failing_outcome(&name, &summary, Some(log.unwrap())));
    }
    let res = result(&job, outcomes);

    let text = finished_text(
        &fx.site(Duration::ZERO, false),
        "abcdef123456",
        &job,
        Some(&res),
    )
    .unwrap();

    assert!(
        text.len() <= REPORT_EXCERPT_BUDGET_BYTES + 4096,
        "{} bytes",
        text.len()
    );
    for i in 0..8 {
        assert!(text.contains(&format!("contract 'x{i}' fails: exit 1")));
    }
    for i in 0..3 {
        assert!(text.contains(&format!("FAILED [criterion {i}]: echo test")));
    }
    assert!(text.contains("output omitted to keep the report short"));
    assert!(text.contains(&format!("loom check {STAGE} --contracts")));
}

#[test]
fn a_contract_summary_prints_unchanged_apart_from_controls() {
    let fx = fixture();
    let job = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    let raw = "contract c1 failed\nOutput of the failing run, quoted as data:\n```text\nplain line\n\u{1b}[31mred\u{7}\n```";
    let outcomes = vec![failing_outcome("contract:c1", raw, None)];
    let res = result(&job, outcomes);

    let text = finished_text(
        &fx.site(Duration::ZERO, false),
        "abcdef123456",
        &job,
        Some(&res),
    )
    .unwrap();

    assert!(!text.contains('\u{1b}'), "no ESC byte:\n{text:?}");
    assert!(!text.contains('\u{7}'), "no BEL byte:\n{text:?}");
    let expected = raw.replace(['\u{1b}', '\u{7}'], "\u{FFFD}");
    assert!(
        text.contains(&expected),
        "expected:\n{expected}\ngot:\n{text}"
    );
}

#[test]
fn an_exhausted_budget_keeps_the_guidance_after_a_completion_block() {
    let fx = fixture();
    let job = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    save_current(&fx.work_dir, &job).unwrap();
    let summary = format!(
        "\u{2717} contracts: contract check failed for stage '{STAGE}':\n  - contract 'a' fails: exit 1\n\
         contract 'a':\n{OUTPUT_LABEL}\n```text\n{}\n```\n{}\nThe failing output names a restriction.",
        "o".repeat(REPORT_EXCERPT_BUDGET_BYTES + 1),
        guidance(STAGE)
    );
    let res = result(&job, vec![failing_outcome("contracts", &summary, None)]);

    let text = finished_text(
        &fx.site(Duration::ZERO, false),
        "abcdef123456",
        &job,
        Some(&res),
    )
    .unwrap();

    assert!(text.contains("  - contract 'a' fails: exit 1"));
    assert!(text.contains(&format!(
        "output omitted to keep the report short; run: loom check {STAGE} --contracts"
    )));
    assert!(!text.contains("oooooooooo"));
    assert!(text.contains(&guidance(STAGE)), "guidance kept:\n{text}");
    assert!(text.contains("The failing output names a restriction."));
}
