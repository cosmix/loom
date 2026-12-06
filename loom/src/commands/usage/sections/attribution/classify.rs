//! Names the class of a tool result from the tool call that produced it.

use crate::commands::usage::transcript::ToolUse;
use crate::fs::docs_root::DocsRoot;

use super::super::reads::{is_knowledge_path, read_path};
use super::super::tools::program_words;

const BUILD_TEST: [&str; 9] = [
    "cargo", "bun", "bunx", "pytest", "uv", "go", "make", "tsc", "eslint",
];
const SEARCH: [&str; 5] = ["rg", "grep", "fd", "find", "ls"];
const FILE_READ: [&str; 7] = ["sed", "cat", "head", "tail", "awk", "less", "more"];

/// `tool` is `None` when the call is outside the retained window.
pub(super) fn tool_result(tool: Option<&ToolUse>) -> String {
    let Some(tool) = tool else {
        return "other-tool".to_owned();
    };
    let class = match tool.name.as_str() {
        "Read" => read_class(tool),
        "Bash" => bash_class(tool),
        "Agent" | "Task" => "agent-report",
        "Skill" => "skill-tool",
        "Edit" | "Write" | "MultiEdit" => "edit-ack",
        "Grep" | "Glob" => "search-tool",
        _ => "other-tool",
    };
    class.to_owned()
}

fn read_class(tool: &ToolUse) -> &'static str {
    let path = read_path(tool).unwrap_or_default();
    if path.contains("loom-skill-catalog") || path.ends_with("SKILL.md") {
        "read:skill"
    } else if is_knowledge_path(&path) {
        "read:knowledge"
    } else if is_plan_or_signal(&path) {
        "read:plan-or-signal"
    } else {
        "read:source-other"
    }
}

fn is_plan_or_signal(path: &str) -> bool {
    names_plans_dir(path)
        || [".loom/", "signals/"]
            .iter()
            .any(|part| path.starts_with(part) || path.contains(&format!("/{part}")))
}

/// Whether `path` has a `<docs root>/plans/` component pair, for any one valid
/// root name: the transcript being attributed may predate a `loom docs move`.
fn names_plans_dir(path: &str) -> bool {
    std::iter::once(0)
        .chain(path.match_indices('/').map(|(index, _)| index + 1))
        .any(|start| {
            path[start..]
                .split_once('/')
                .is_some_and(|(component, rest)| {
                    DocsRoot::parse(component).is_ok() && rest.starts_with("plans/")
                })
        })
}

fn bash_class(tool: &ToolUse) -> &'static str {
    let command = tool
        .input
        .get("command")
        .and_then(|command| command.as_str())
        .unwrap_or_default();
    let word = program_words(command).first().copied().unwrap_or_default();
    if BUILD_TEST.contains(&word) {
        "bash:build-test"
    } else if word == "loom" {
        "bash:loom"
    } else if word == "git" {
        "bash:git"
    } else if SEARCH.contains(&word) {
        "bash:search"
    } else if FILE_READ.contains(&word) {
        "bash:file-read"
    } else {
        "bash:other"
    }
}
