use crate::codex::limits::UNIT_DEADLINE_MS;
use crate::native_worker::ids::NATIVE_DEADLINE_SECS;

#[test]
fn codex_deadline_has_one_source() {
    assert_eq!(UNIT_DEADLINE_MS, NATIVE_DEADLINE_SECS * 1_000);
    let deadline = format!("{NATIVE_DEADLINE_SECS} s deadline");
    let template = include_str!("../../../CLAUDE.md.template");
    let row = template
        .lines()
        .find(|line| line.starts_with('|') && line.contains("--model <tier>"))
        .expect("Rule 7 Codex worker row");
    assert!(row.contains(&deadline), "Rule 7 must state the {deadline}");
    let skill = include_str!("../../../skills/loom-orchestration/SKILL.md");
    assert!(
        skill.contains(&deadline),
        "orchestration skill must state the {deadline}"
    );
}
