use super::record_check;
use crate::host_verify::child::SUMMARY_MAX_BYTES;
use crate::host_verify::child_progress::Progress;
use crate::host_verify::tests_wait::{fixture, OLD_JOB, STAGE};
use crate::verify::completion::FROZEN_FILES_LABEL;
use crate::verify::contracts::completion::{ContractCheck, ContractVerdict, OUTPUT_LABEL};

fn verdict(id: &str, failures: Vec<String>, output: Option<String>) -> ContractVerdict {
    ContractVerdict {
        id: id.to_string(),
        failures,
        marker: None,
        output,
    }
}

fn excerpt_with_backticks(bytes: usize) -> String {
    let prefix = "head ``` middle\n";
    let mut text = String::from(prefix);
    text.push_str(&"x".repeat(bytes.saturating_sub(prefix.len())));
    text
}

#[test]
fn an_oversized_summary_drops_the_output_block_whole() {
    let fx = fixture();
    let progress = Progress::new(&fx.work_dir, STAGE, OLD_JOB);
    let failures: Vec<String> = (0..96)
        .map(|i| format!("failure line {i:03}: {}", "f".repeat(50)))
        .collect();
    // The lines alone fit the summary limit; with the ~3 KB block they do not.
    let lines_len = failures.join("\n").len();
    assert!((6 * 1024..SUMMARY_MAX_BYTES - 1024).contains(&lines_len));
    let output = excerpt_with_backticks(3_000);
    let check = ContractCheck {
        drift: Vec::new(),
        contracts: vec![
            verdict("long", failures.clone(), Some(output.clone())),
            verdict("short", vec!["short failure".into()], Some(output)),
        ],
    };

    record_check(&progress, &check);
    let outcomes = progress.take_outcomes();

    let long_summary = &outcomes[0].summary;
    assert!(long_summary.len() <= SUMMARY_MAX_BYTES);
    assert!(!long_summary.contains(OUTPUT_LABEL));
    for line in &failures {
        assert!(long_summary.contains(line), "missing line: {line}");
    }

    let short_summary = &outcomes[1].summary;
    assert!(short_summary.contains(OUTPUT_LABEL));
    let after_label = short_summary.split_once(OUTPUT_LABEL).unwrap().1;
    let fence = after_label
        .lines()
        .nth(1)
        .unwrap()
        .strip_suffix("text")
        .unwrap();
    assert!(fence.len() >= 4, "expected fence longer than ```: {fence}");
    assert_eq!(short_summary.lines().last(), Some(fence));
}

#[test]
fn a_failing_contract_records_its_output_block() {
    let fx = fixture();
    let progress = Progress::new(&fx.work_dir, STAGE, OLD_JOB);
    let check = ContractCheck {
        drift: vec!["src/frozen.rs changed".into()],
        contracts: vec![
            verdict("a", Vec::new(), None),
            verdict("b", vec!["boom".into()], Some("boom line\n".into())),
        ],
    };

    record_check(&progress, &check);
    let outcomes = progress.take_outcomes();

    assert_eq!(outcomes.len(), 3);
    assert_eq!(outcomes[0].label, FROZEN_FILES_LABEL);
    assert!(!outcomes[0].passed);
    assert_eq!(outcomes[1].label, "contract:a");
    assert!(outcomes[1].passed);
    assert_eq!(outcomes[1].summary, "contract 'a' passes");
    assert_eq!(outcomes[2].label, "contract:b");
    assert!(!outcomes[2].passed);
    assert!(outcomes[2].summary.contains(OUTPUT_LABEL));
    assert!(outcomes[2].summary.contains("boom line"));
}

#[test]
fn a_huge_output_is_cut_to_the_summary_limit() {
    let fx = fixture();
    let progress = Progress::new(&fx.work_dir, STAGE, OLD_JOB);
    let check = ContractCheck {
        drift: Vec::new(),
        contracts: vec![verdict(
            "huge",
            vec!["contract failed".into()],
            Some("y".repeat(20 * 1024)),
        )],
    };

    record_check(&progress, &check);
    let outcomes = progress.take_outcomes();

    assert_eq!(outcomes.len(), 1);
    assert!(outcomes[0].summary.len() <= SUMMARY_MAX_BYTES);
}
