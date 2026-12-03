use serde_json::json;

use super::git_add::check;
use crate::hooks::guard::context::Context;
use crate::hooks::guard::verdict::Verdict;

fn blocks(command: &str) -> bool {
    let payload = json!({"tool_name": "Bash", "tool_input": {"command": command}});
    let verdict = check(&Context::for_test(&[], payload)).unwrap();
    matches!(verdict, Verdict::Block(_))
}

#[test]
fn a_global_option_value_does_not_hide_the_add() {
    for command in [
        "git --work-tree . add -A",
        "git --git-dir .git add .",
        "git --namespace ns add --all",
        "git --work-tree=. add -A",
        "git --git-dir=.git add .",
        "git --namespace=ns add .loom/work",
        "git -C sub -c core.quotepath=off add -A",
    ] {
        assert!(blocks(command), "{command}");
    }
}

#[test]
fn a_global_option_value_is_not_the_subcommand() {
    for command in [
        "git --work-tree add status .",
        "git --git-dir .git add src/lib.rs",
        "git --namespace=ns log -- .",
        "git --work-tree",
    ] {
        assert!(!blocks(command), "{command}");
    }
}
