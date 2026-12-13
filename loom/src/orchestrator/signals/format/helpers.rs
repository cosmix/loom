use crate::handoff::schema::HandoffV2;
use crate::models::stage::Stage;
use crate::orchestrator::core::MAX_STALL_RECOVERIES;
use crate::orchestrator::monitor::stall_line::STALL_ESCALATION_MULTIPLIER;

use super::super::types::DependencyStatus;

/// Format the per-subagent response-budget block.
///
/// Emitted only for stages that set `subagent_timeout_secs` explicitly, by both
/// the semi-stable path and the recovery path.
///
/// The section states the stage's budget as the IDLE threshold for a stall and
/// how to wait on workers (distinct from the watch's `--timeout`), then what
/// the orchestrator does to a silent session: warn after one budget, kill and
/// re-queue at `STALL_ESCALATION_MULTIPLIER` budgets, park for human review
/// after `MAX_STALL_RECOVERIES` recoveries, park a never-worked session at one
/// budget, the holds that keep a kill back, and the allowance of a running
/// `loom stage complete`. The full doctrine for how to wait is never generated
/// into a signal: BLOCK-C is static-only, pinned byte-for-byte in
/// `skills/loom-orchestration/SKILL.md` "## Rule 6 — Subagents" by
/// `tests_doctrine_waiting.rs`, and reaches the agent through that skill,
/// loaded when the orchestrator spawns its first subagent.
pub(crate) fn format_subagent_timeout_section(timeout_secs: u64) -> String {
    let consequences = stall_consequences(timeout_secs);
    format!(
        "## Subagent Response Budget\n\n\
         This stage's heartbeat budget is {timeout_secs}s. A worker started in the foreground \
         returns its own result and needs no watch. For workers started with \
         `run_in_background: true` (and for Codex workers), run ONE \
         `loom subagents watch --worker ... --timeout 3600` through the Bash tool's \
         `run_in_background`, naming every such worker in that single owned wait; never issue \
         another watch. The budget is the idle threshold for a stall, never a deadline on the \
         subagent's own work: only idle time past {timeout_secs}s with no transcript growth \
         signals a stall, and a stall is no proof of death.\n\n\
         {consequences}\n\n"
    )
}

/// What the orchestrator does to a silent session. A zero budget never
/// escalates (`monitor::stall_line::is_stall_escalation`), so loom only warns.
fn stall_consequences(timeout_secs: u64) -> String {
    if timeout_secs == 0 {
        return "This budget is zero, so loom only warns about a silent session: its silence \
                never escalates."
            .to_string();
    }
    let escalation = timeout_secs.saturating_mul(STALL_ESCALATION_MULTIPLIER);
    let multiplier = STALL_ESCALATION_MULTIPLIER;
    let recoveries = MAX_STALL_RECOVERIES;
    let holds = join_holds(STALL_HOLDS);
    format!(
        "The orchestrator acts on a silent session. After {timeout_secs}s without a heartbeat it \
         warns. After {escalation}s ({multiplier} budgets) of silence loom kills the session, \
         writes a stall handoff and re-queues the stage for a continuation session. After \
         {recoveries} such recoveries the stage parks for human review instead. A session that \
         never made a tool call is not re-queued: the stage parks after {timeout_secs}s. These \
         hold a kill back while they last: {holds}. A Claude subagent counts as running while its \
         transcript has grown within the last {escalation}s. While `loom stage complete` runs, the line \
         extends to that completion's own allowance; a completion that truly hangs is still \
         recovered."
    )
}

/// The checks in `loom/src/orchestrator/core/event_handler/recover_hung.rs` and
/// `recover_hung_forward.rs` that keep a stall takedown back. The subagent hold
/// is `foreground_stall_facts` holding the kill while `claude_start_running`
/// reports a running start of the session. Add a hold here when one is added
/// there.
const STALL_HOLDS: &[&str] = &[
    "a running host job of this stage",
    "a foreground command whose CPU time is still growing",
    "a native Codex worker that has not stopped",
    "a completion blocker recorded for this stage",
    "a Claude subagent of this session that is still running",
];

/// Render `holds` as `a`, `a and b`, or `a, b, and c`.
fn join_holds(holds: &[&str]) -> String {
    match holds {
        [] => String::new(),
        [only] => (*only).to_string(),
        [first, second] => format!("{first} and {second}"),
        [init @ .., last] => format!("{}, and {last}", init.join(", ")),
    }
}

/// Format a table showing dependency status for inclusion in signals
pub fn format_dependency_table(deps: &[DependencyStatus]) -> String {
    let mut table = String::new();
    table.push_str("| Dependency | Status |\n");
    table.push_str("|------------|--------|\n");

    for dep in deps {
        let name = &dep.name;
        let status = &dep.status;
        table.push_str(&format!("| {name} | {status} |\n"));
    }

    table
}

/// Format outputs from dependency stages for inclusion in signals.
///
/// This produces a clear, structured format that agents can easily parse:
/// ```text
/// ### From stage-name
///
/// - **key**: value
///   > Description of what this output represents
/// ```
pub(super) fn format_dependency_outputs(deps: &[&DependencyStatus]) -> String {
    let mut content = String::new();

    for dep in deps {
        content.push_str(&format!("### From {}\n\n", dep.name));

        for output in &dep.outputs {
            // Format value based on type
            let value_str = match &output.value {
                serde_json::Value::String(s) => format!("`\"{s}\"`"),
                serde_json::Value::Null => "`null`".to_string(),
                serde_json::Value::Bool(b) => format!("`{b}`"),
                serde_json::Value::Number(n) => format!("`{n}`"),
                serde_json::Value::Array(_) | serde_json::Value::Object(_) => {
                    let json = serde_json::to_string(&output.value).unwrap_or_default();
                    format!("```json\n{json}\n```")
                }
            };

            content.push_str(&format!("- **{}**: {}\n", output.key, value_str));
            content.push_str(&format!("  > {}\n\n", output.description));
        }
    }

    content
}

/// Extract task list from stage definition
pub(in crate::orchestrator::signals) fn extract_tasks_from_stage(stage: &Stage) -> Vec<String> {
    let mut tasks = Vec::new();

    if let Some(desc) = &stage.description {
        tasks.extend(extract_tasks_from_description(desc));
    }

    if tasks.is_empty() && !stage.acceptance.is_empty() {
        for criterion in &stage.acceptance {
            tasks.push(criterion.command().to_string());
        }
    }

    tasks
}

/// Extract tasks from markdown description text
///
/// Recognizes:
/// - Bullet lists (- task or * task)
/// - Numbered lists (1. task or 1) task)
pub fn extract_tasks_from_description(description: &str) -> Vec<String> {
    let mut tasks = Vec::new();

    for line in description.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            tasks.push(trimmed[2..].trim().to_string());
        } else if let Some(task) = super::super::helpers::numbered_item(trimmed) {
            tasks.push(task.trim().to_string());
        }
    }

    tasks
}

/// Format a V2 structured handoff for inclusion in signals
pub(super) fn format_structured_handoff(handoff: &HandoffV2) -> String {
    let mut content = String::new();

    content.push_str(&format!(
        "**Previous Session**: {} | **Context**: {} tokens\n\n",
        handoff.session_id, handoff.context_tokens
    ));

    push_completed_tasks(&mut content, handoff);
    push_key_decisions(&mut content, handoff);
    push_bullet_section(
        &mut content,
        "### Discovered Facts\n\n",
        &handoff.discovered_facts,
    );
    push_bullet_section(
        &mut content,
        "### Open Questions\n\n",
        &handoff.open_questions,
    );
    push_next_actions(&mut content, handoff);
    push_git_state(&mut content, handoff);
    push_files_read(&mut content, handoff);
    push_files_modified(&mut content, handoff);

    content
}

fn push_completed_tasks(content: &mut String, handoff: &HandoffV2) {
    if !handoff.completed_tasks.is_empty() {
        content.push_str("### Completed Tasks\n\n");
        for task in &handoff.completed_tasks {
            content.push_str(&format!("- {}\n", task.description));
            if !task.files.is_empty() {
                for file in &task.files {
                    content.push_str(&format!("  - `{file}`\n"));
                }
            }
        }
        content.push('\n');
    }
}

fn push_key_decisions(content: &mut String, handoff: &HandoffV2) {
    if !handoff.key_decisions.is_empty() {
        content.push_str("### Key Decisions\n\n");
        content.push_str("| Decision | Rationale |\n");
        content.push_str("|----------|----------|\n");
        for decision in &handoff.key_decisions {
            let dec_escaped = decision.decision.replace('|', "\\|");
            let rat_escaped = decision.rationale.replace('|', "\\|");
            content.push_str(&format!("| {dec_escaped} | {rat_escaped} |\n"));
        }
        content.push('\n');
    }
}

fn push_bullet_section(content: &mut String, heading: &str, items: &[String]) {
    if !items.is_empty() {
        content.push_str(heading);
        for item in items {
            content.push_str(&format!("- {item}\n"));
        }
        content.push('\n');
    }
}

fn push_next_actions(content: &mut String, handoff: &HandoffV2) {
    if !handoff.next_actions.is_empty() {
        content.push_str("### Next Actions (Prioritized)\n\n");
        for (i, action) in handoff.next_actions.iter().enumerate() {
            content.push_str(&format!("{}. {action}\n", i + 1));
        }
        content.push('\n');
    }
}

fn push_git_state(content: &mut String, handoff: &HandoffV2) {
    if handoff.branch.is_some()
        || !handoff.commits.is_empty()
        || !handoff.uncommitted_files.is_empty()
    {
        content.push_str("### Git State\n\n");
        if let Some(branch) = &handoff.branch {
            content.push_str(&format!("- **Branch**: {branch}\n"));
        }
        if !handoff.commits.is_empty() {
            content.push_str("- **Commits**:\n");
            for commit in &handoff.commits {
                content.push_str(&format!("  - `{}` {}\n", commit.hash, commit.message));
            }
        }
        if !handoff.uncommitted_files.is_empty() {
            content.push_str("- **Uncommitted Changes**:\n");
            for file in &handoff.uncommitted_files {
                content.push_str(&format!("  - {file}\n"));
            }
        }
        content.push('\n');
    }
}

fn push_files_read(content: &mut String, handoff: &HandoffV2) {
    if !handoff.files_read.is_empty() {
        content.push_str("### Files Read for Context\n\n");
        for file_ref in &handoff.files_read {
            let ref_str = file_ref.to_ref_string();
            content.push_str(&format!("- `{ref_str}` - {}\n", file_ref.purpose));
        }
        content.push('\n');
    }
}

fn push_files_modified(content: &mut String, handoff: &HandoffV2) {
    if !handoff.files_modified.is_empty() {
        content.push_str("### Files Modified\n\n");
        for file in &handoff.files_modified {
            content.push_str(&format!("- `{file}`\n"));
        }
        content.push('\n');
    }
}

/// Append the "stage end sequence" recap emitted at the end of "## Immediate
/// Tasks" in the recitation section — the order commits must follow, restated
/// at maximum attention (Manus recitation pattern) alongside the task list.
pub(super) fn append_stage_end_sequence(content: &mut String) {
    content.push('\n');
    content.push_str("**Stage end sequence (in this order, nothing skipped):** every subagent returned → format → `loom check <stage-id>` ONCE, beside the final review round → ONE fix worker takes every finding and every failed criterion → once it returns, `loom check <stage-id> --criterion <n>` for each criterion that failed (none failed: no check) and `loom check <stage-id> --static` → one re-review → `loom stage commit` (orchestrator only, one logical commit per concern) → `loom stage complete <stage-id>`. Run no `loom check` between the last review round and `loom stage complete`, except `--static` before `loom stage commit`: completion verifies every criterion. A commit before this point is premature.\n");
}

/// Append the package-manager-cache carve-out note to the sandbox section,
/// shown whenever the sandbox is enabled (`format/sandbox_section.rs`).
pub(super) fn append_package_cache_note(content: &mut String) {
    content.push_str("**Package-manager caches:** your home directory grants write access to the cargo and rustup caches only. Every other ecosystem (bun, npm, pnpm, yarn, deno, uv, pip, go, gradle, maven) writes its cache into this stage's own cache root, which the launcher exports through the tools' own environment variables (`XDG_CACHE_HOME`, `BUN_INSTALL_CACHE_DIR`, `UV_CACHE_DIR`, `GOMODCACHE`, ...); keep them as exported and never point a tool back at your own caches, which are read-only here. So `bun install`, `cargo add`, `uv sync` and `go get` work inside this sandbox. One limit: relocating `CARGO_HOME` or `RUSTUP_HOME` is not covered, and a toolchain install under a read-only directory fails. `EROFS` / `Read-only file system` from a package manager means a tool reached a real cache or a toolchain directory: block the stage with `loom stage block <stage-id> \"<path> is read-only in the sandbox\"`; do not work around it.\n\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_multi_digit_numbered_tasks() {
        let text = (1..=12)
            .map(|i| format!("{i}. task {i}\n"))
            .collect::<String>();
        let tasks = extract_tasks_from_description(&text);
        assert_eq!(tasks.len(), 12);
        assert_eq!(tasks[11], "task 12");
    }

    #[test]
    fn the_package_cache_note_names_loom_stage_block() {
        let mut note = String::new();
        append_package_cache_note(&mut note);

        assert!(note.starts_with("**Package-manager caches:**"));
        assert!(note.contains("loom stage block"));
        assert!(!note.contains("report it as a blocker"));
    }

    #[test]
    fn the_package_cache_note_states_the_per_session_caches() {
        let mut note = String::new();
        append_package_cache_note(&mut note);

        assert!(note.starts_with("**Package-manager caches:**"));
        assert!(note.contains("read-only"));
        assert!(note.contains("CARGO_HOME"));
    }

    #[test]
    fn the_package_cache_note_no_longer_grants_the_real_caches() {
        let mut note = String::new();
        append_package_cache_note(&mut note);

        for retired in ["are writable", "allow_write entry", "does not exist yet"] {
            assert!(!note.contains(retired), "{retired}");
        }
    }

    #[test]
    fn the_budget_copy_computes_its_numbers_from_the_monitor_constants() {
        for timeout in [450, 900] {
            let section = format_subagent_timeout_section(timeout);
            for needle in [
                format!("{}s", timeout * STALL_ESCALATION_MULTIPLIER),
                format!("{STALL_ESCALATION_MULTIPLIER} budgets"),
                format!("After {MAX_STALL_RECOVERIES} such recoveries"),
                "kills the session".to_string(),
                "re-queues the stage".to_string(),
            ] {
                assert!(section.contains(&needle), "{needle}: {section}");
            }
            for stale in ["ADVISORY", "never kills or retries"] {
                assert!(!section.contains(stale), "{stale}: {section}");
            }
        }
    }

    #[test]
    fn a_zero_budget_promises_no_kill_and_no_park() {
        let section = format_subagent_timeout_section(0);
        assert!(section.contains("loom only warns"), "{section}");
        for promise in ["After 0s", "kills the session", "re-queues", "parks"] {
            assert!(!section.contains(promise), "{promise}: {section}");
        }
    }

    #[test]
    fn every_hold_in_the_list_is_rendered() {
        let section = format_subagent_timeout_section(900);
        for hold in STALL_HOLDS {
            assert!(section.contains(hold), "{hold}: {section}");
        }
    }
}
