//! Contracts: the pipeline runs `/address` only for a written review, a run without Codex is
//! Claude `/pressure` alone with a truthful record, the marker hook allows only the exact marker
//! command, and the completion instruction covers a command that ends early.

use std::path::{Path, PathBuf};

use anyhow::Result;
use tempfile::TempDir;

use super::instruction::{is_marker_command, marker_command};
use super::paths::agy_report_path;
use super::{
    completion_instruction, run_pipeline, MarkerHome, PipelineInput, PipelineOutcome,
    PressureDriver, PressureResult, StepVerdict,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    Delete(PathBuf),
    Pressure { round: u32, codex: bool },
    Address(u32),
    Skipped(u32),
}

/// Records every driver call in one ordered list; `review` is what `run_pressure` writes to the
/// report, or nothing when it is `None`.
struct ContractDriver {
    calls: Vec<Call>,
    report: PathBuf,
    review: Option<&'static str>,
    codex_invocations: Vec<String>,
}

impl ContractDriver {
    fn new(report: &Path, review: Option<&'static str>) -> Self {
        Self {
            calls: Vec::new(),
            report: report.to_path_buf(),
            review,
            codex_invocations: Vec::new(),
        }
    }
}

impl PressureDriver for ContractDriver {
    fn delete_report(&mut self, report: &Path) -> Result<()> {
        self.calls.push(Call::Delete(report.to_path_buf()));
        match std::fs::remove_file(report) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.into()),
            _ => Ok(()),
        }
    }

    fn run_pressure(
        &mut self,
        round: u32,
        _claude: &str,
        codex: Option<&str>,
        _agy: Option<&str>,
    ) -> Result<PressureResult> {
        self.calls.push(Call::Pressure {
            round,
            codex: codex.is_some(),
        });
        if let Some(invocation) = codex {
            self.codex_invocations.push(invocation.to_owned());
        }
        if let Some(bytes) = self.review {
            std::fs::write(&self.report, bytes)?;
        }
        Ok(PressureResult {
            verdict: StepVerdict::Continue,
            codex_model_used: codex.map(|_| "gpt-6.2-sol".to_owned()),
            agy_model_used: None,
        })
    }

    fn run_address(&mut self, round: u32, _slash: &str) -> Result<StepVerdict> {
        self.calls.push(Call::Address(round));
        Ok(StepVerdict::Continue)
    }

    fn address_skipped(&mut self, round: u32) -> Result<StepVerdict> {
        self.calls.push(Call::Skipped(round));
        Ok(StepVerdict::Continue)
    }
}

/// A plan file in a temporary directory and the report path beside it.
fn scene() -> (TempDir, PathBuf, PathBuf) {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-test.md");
    let report = dir.path().join("codex-PLAN-test.md");
    std::fs::write(&plan, "# Test plan\n\n<!-- END loom METADATA -->\n").unwrap();
    (dir, plan, report)
}

/// Run the pipeline and return the recorded line.
fn recorded(driver: &mut ContractDriver, plan: &Path, rounds: u32, codex: bool) -> String {
    let report = driver.report.clone();
    let agy_report = agy_report_path(plan);
    let input = PipelineInput {
        rounds,
        invocation: "PLAN-test.md",
        report: &report,
        plan_path: plan,
        claude_model: "opus",
        today: chrono::NaiveDate::from_ymd_opt(2026, 10, 26).unwrap(),
        codex,
        agy_report: &agy_report,
        agy: false,
    };
    match run_pipeline(driver, &input).unwrap() {
        PipelineOutcome::Recorded { line } => line,
        other => panic!("expected a recorded run, got {other:?}"),
    }
}

fn addressed_rounds(calls: &[Call]) -> Vec<u32> {
    calls
        .iter()
        .filter_map(|call| match call {
            Call::Address(round) => Some(*round),
            _ => None,
        })
        .collect()
}

fn skipped_rounds(calls: &[Call]) -> Vec<u32> {
    calls
        .iter()
        .filter_map(|call| match call {
            Call::Skipped(round) => Some(*round),
            _ => None,
        })
        .collect()
}

#[test]
fn a_round_without_a_review_skips_address() {
    let (_dir, plan, report) = scene();
    let mut driver = ContractDriver::new(&report, None);

    let line = recorded(&mut driver, &plan, 2, true);

    assert_eq!(addressed_rounds(&driver.calls), Vec::<u32>::new());
    assert_eq!(skipped_rounds(&driver.calls), vec![1, 2]);
    assert!(
        line.contains("Codex review missing in round 1, 2"),
        "{line}"
    );
}

#[test]
fn a_blank_review_counts_as_missing() {
    let (_dir, plan, report) = scene();
    let mut driver = ContractDriver::new(&report, Some("  \n \n  \n"));

    recorded(&mut driver, &plan, 1, true);

    assert_eq!(addressed_rounds(&driver.calls), Vec::<u32>::new());
    assert_eq!(skipped_rounds(&driver.calls), vec![1]);
}

#[test]
fn a_written_review_is_addressed() {
    let (_dir, plan, report) = scene();
    let mut driver = ContractDriver::new(&report, Some("1. a finding"));

    let line = recorded(&mut driver, &plan, 1, true);

    assert!(driver.calls.contains(&Call::Pressure {
        round: 1,
        codex: true
    }));
    assert_eq!(driver.codex_invocations.len(), 1);
    assert!(
        driver.codex_invocations[0].starts_with("$pressure "),
        "{:?}",
        driver.codex_invocations
    );
    assert_eq!(addressed_rounds(&driver.calls), vec![1]);
    assert_eq!(skipped_rounds(&driver.calls), Vec::<u32>::new());
    assert!(line.ends_with("review addressed"), "{line}");
}

#[test]
fn a_run_without_codex_is_claude_only() {
    let (_dir, plan, report) = scene();
    let agy_report = agy_report_path(&plan);
    std::fs::write(&report, "1. stale").unwrap();
    std::fs::write(&agy_report, "1. stale").unwrap();
    let mut driver = ContractDriver::new(&report, None);

    let line = recorded(&mut driver, &plan, 2, false);

    assert_eq!(
        driver.calls,
        vec![
            Call::Delete(report.clone()),
            Call::Delete(agy_report.clone()),
            Call::Pressure {
                round: 1,
                codex: false
            },
            Call::Delete(report.clone()),
            Call::Delete(agy_report.clone()),
            Call::Pressure {
                round: 2,
                codex: false
            },
            Call::Delete(report.clone()),
            Call::Delete(agy_report.clone()),
        ]
    );
    assert!(driver.codex_invocations.is_empty());
    assert!(!report.exists(), "the report outlived a Claude-only run");
    assert!(
        !agy_report.exists(),
        "the agy report outlived a Claude-only run"
    );
    assert!(
        line.ends_with("2 rounds, Claude review only (Codex not installed)"),
        "{line}"
    );
    assert!(!line.contains(", Codex "), "{line}");
    assert!(!line.contains(", Agy "), "{line}");
}

#[test]
fn only_the_exact_marker_command_is_allowed() {
    let plain = Path::new("/w/.loom/work/pressure/claude-1.done");
    let quoted = Path::new("/w with space/it's/claude-1.done");
    for (marker, other) in [(plain, quoted), (quoted, plain)] {
        let command = marker_command(marker);
        assert!(is_marker_command(&command, marker), "{command}");
        assert!(
            is_marker_command(&format!(" {command}\n"), marker),
            "{command}"
        );
        let refused = [
            format!("{command}; rm -rf x"),
            format!("{command} && rm -rf x"),
            format!("{command}\nrm -rf x"),
            format!("{command} /etc/passwd"),
            "touch -- /w/.loom/work/pressure/other.done".to_owned(),
            marker_command(other),
            String::new(),
        ];
        for candidate in refused {
            assert!(
                !is_marker_command(&candidate, marker),
                "allowed {candidate:?} for {}",
                marker.display()
            );
        }
    }
}

#[test]
fn the_instruction_names_the_early_end() {
    let marker = Path::new("/w/.loom/work/pressure/claude-1.done");
    for home in [MarkerHome::Workspace, MarkerHome::PlanSession] {
        let text = completion_instruction(marker, home);
        assert!(text.contains(&marker_command(marker)), "{home:?}: {text}");
        assert!(
            text.contains("or tells you to stop without changing anything"),
            "{home:?}: {text}"
        );
        assert!(
            text.contains("after every subagent has finished"),
            "{home:?}: {text}"
        );
    }
}
