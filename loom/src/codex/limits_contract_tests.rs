use crate::native_worker::ids::NATIVE_DEADLINE_SECS;

#[test]
fn codex_deadline_has_one_source() {
    let deadline = format!("{NATIVE_DEADLINE_SECS} s deadline");
    let skill = include_str!("../../../skills/loom-orchestration/SKILL.md");
    assert!(
        skill.contains(&deadline),
        "orchestration skill must state the {deadline}"
    );
}
