//! Contracts for the `signal-defects` stage: one memory section per signal,
//! an empty-memory warning only on resumed work, and a subagent budget copy
//! whose numbers come from the monitor's own constants.

use std::path::{Path, PathBuf};

use loom::models::session::Session;
use loom::models::stage::{Stage, StageType};
use loom::models::worktree::Worktree;
use loom::orchestrator::signals::{
    format_signal_with_metrics, generate_recovery_signal, EmbeddedContext, RecoverySignalContent,
};
use tempfile::TempDir;

const MEMORY_HEADING: &str = "## Stage Memory";
const NO_MEMORY_PARAGRAPH: &str = "No memory entries are recorded for this stage";
const BUDGET_HEADING: &str = "## Subagent Response Budget";

fn stage(stage_type: StageType) -> Stage {
    Stage {
        id: "s1".to_string(),
        name: "Signal stage".to_string(),
        stage_type,
        ..Stage::default()
    }
}

fn fresh_signal(stage_type: StageType, ctx: &EmbeddedContext) -> String {
    let mut session = Session::new();
    session.assign_to_stage("s1".to_string());
    let worktree = Worktree::new("s1".into(), "/repo/.worktrees/s1".into(), "loom/s1".into());
    let stage = stage(stage_type);
    format_signal_with_metrics(&session, &stage, &worktree, &[], None, None, ctx).content
}

fn recovery_work_dir(temp: &TempDir) -> PathBuf {
    let work_dir = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(work_dir.join("stages")).unwrap();
    work_dir
}

fn recovered_signal(stage_type: StageType, work_dir: &Path) -> String {
    let content = RecoverySignalContent::for_crash(
        "session-recovered".into(),
        "s1".into(),
        "session-crashed".into(),
        None,
        1,
    );
    let path = generate_recovery_signal(&content, &stage(stage_type), work_dir).unwrap();
    std::fs::read_to_string(path).unwrap()
}

fn heading_count(signal: &str, heading: &str) -> usize {
    signal.lines().filter(|l| l.trim_end() == heading).count()
}

/// The body of the section under `heading`, up to the next `## ` heading.
fn section<'a>(signal: &'a str, heading: &str) -> &'a str {
    let start = signal
        .find(&format!("{heading}\n"))
        .unwrap_or_else(|| panic!("no {heading:?} section:\n{signal}"));
    let body = &signal[start + heading.len()..];
    body.find("\n## ").map_or(body, |end| &body[..end])
}

fn assert_memory(label: &str, signal: &str, warns: bool) {
    assert_eq!(
        heading_count(signal, MEMORY_HEADING),
        1,
        "{label}: expected exactly one {MEMORY_HEADING:?}:\n{signal}"
    );
    let warnings = signal.matches(NO_MEMORY_PARAGRAPH).count();
    assert_eq!(
        warnings,
        usize::from(warns),
        "{label}: empty-memory paragraph count:\n{signal}"
    );
}

fn assert_distill_memory_is_bare(label: &str, signal: &str) {
    assert_memory(label, signal, false);
    let memory = section(signal, MEMORY_HEADING);
    assert!(
        !memory.contains("loom memory note"),
        "{label}: distill memory section asks for notes:\n{memory}"
    );
    assert!(
        !memory.contains('\u{250C}'),
        "{label}: distill memory section draws a box:\n{memory}"
    );
}

fn resumed_context(memory: Option<&str>) -> EmbeddedContext {
    EmbeddedContext {
        handoff_content: Some("# Handoff\n\nParser work started; tests pending.\n".into()),
        memory_content: memory.map(str::to_string),
        ..Default::default()
    }
}

#[test]
fn one_memory_section_warning_only_when_resumed() {
    let empty = EmbeddedContext::default();
    for stage_type in [StageType::Standard, StageType::IntegrationVerify] {
        let signal = fresh_signal(stage_type, &empty);
        assert_memory(&format!("fresh {stage_type:?}"), &signal, false);
    }
    let distill = fresh_signal(StageType::KnowledgeDistill, &empty);
    assert_distill_memory_is_bare("fresh distill", &distill);

    let handoff = fresh_signal(StageType::Standard, &resumed_context(None));
    assert_memory("fresh standard with handoff", &handoff, true);
    let remembered = resumed_context(Some("- [note] parser half done"));
    let with_memory = fresh_signal(StageType::Standard, &remembered);
    assert_memory("handoff with memory", &with_memory, false);
    assert!(with_memory.contains("parser half done"), "{with_memory}");

    let temp = tempfile::tempdir().unwrap();
    let work_dir = recovery_work_dir(&temp);
    let recovered = recovered_signal(StageType::Standard, &work_dir);
    assert_memory("recovered standard", &recovered, true);

    let temp = tempfile::tempdir().unwrap();
    let work_dir = recovery_work_dir(&temp);
    let recovered = recovered_signal(StageType::KnowledgeDistill, &work_dir);
    assert_distill_memory_is_bare("recovered distill", &recovered);
}

fn budget_section(timeout_secs: u64) -> String {
    let ctx = EmbeddedContext {
        subagent_timeout_secs: Some(timeout_secs),
        ..Default::default()
    };
    let signal = fresh_signal(StageType::Standard, &ctx);
    assert_eq!(
        heading_count(&signal, BUDGET_HEADING),
        1,
        "budget {timeout_secs}s: one budget section:\n{signal}"
    );
    section(&signal, BUDGET_HEADING).to_string()
}

#[test]
fn budget_copy_numbers_come_from_the_monitor() {
    // STALL_ESCALATION_MULTIPLIER is 3 and MAX_STALL_RECOVERIES is 2.
    for (timeout_secs, kill_line, other_line) in [(450, "1350s", "2700s"), (900, "2700s", "1350s")]
    {
        let copy = budget_section(timeout_secs);
        let label = format!("budget {timeout_secs}s");
        assert!(
            copy.contains(&format!("{timeout_secs}s")),
            "{label}:\n{copy}"
        );
        assert!(copy.contains(kill_line), "{label}: no {kill_line}:\n{copy}");
        assert!(
            !copy.contains(other_line),
            "{label}: typed {other_line}:\n{copy}"
        );
        for needle in ["After 2 such recoveries", "kills the session"] {
            assert!(copy.contains(needle), "{label}: no {needle:?}:\n{copy}");
        }
        for stale in [
            "ADVISORY",
            "never kills or retries",
            "recovery stays with you",
        ] {
            assert!(
                !copy.contains(stale),
                "{label}: still says {stale:?}:\n{copy}"
            );
        }
    }
}
