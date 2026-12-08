//! Contracts for the chat-ending rule, the dependents check and the write-scope rule in the
//! session brief and the planning plugin's skills.

use crate::assets::PLAN_PLUGIN;

const BRIEF: &str = include_str!("text/common_brief.md");

/// Collapses every whitespace run to one space, so a wrapped sentence still matches.
fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn skill(name: &str) -> String {
    let key = format!("skills/{name}/SKILL.md");
    let text = PLAN_PLUGIN
        .iter()
        .find_map(|&(path, text)| (path == key).then_some(text))
        .unwrap_or_else(|| panic!("missing embedded asset: {key}"));
    collapse(text)
}

/// The brief's text from the line `## Ending the chat` up to the next `## ` line.
fn ending_section() -> String {
    let mut lines = BRIEF
        .lines()
        .skip_while(|line| *line != "## Ending the chat");
    let heading = lines.next().expect("brief has a '## Ending the chat' line");
    let body: Vec<&str> = lines.take_while(|line| !line.starts_with("## ")).collect();
    collapse(&format!("{heading}\n{}", body.join("\n")))
}

#[test]
fn a_named_set_stays_open_until_each_item_is_settled() {
    let section = ending_section();
    for required in [
        "is done when every item in the set is settled with the user or the user chose to leave it open",
        "Never move an item to `## Open questions`, or leave it there, on your own judgment and then end the chat",
        "Do not ask whether there is anything else",
    ] {
        assert!(
            section.contains(required),
            "Ending the chat lacks {required:?}:\n{section}"
        );
    }
    assert!(
        !section.contains("every point still open under"),
        "Ending the chat still lets the agent file open points and end:\n{section}"
    );
}

#[test]
fn brainstorming_leaves_the_end_to_the_brief() {
    let brainstorming = skill("brainstorming");
    assert!(
        !brainstorming.contains("End when the discussion settles"),
        "brainstorming still ends once the discussion settles"
    );
    assert!(
        brainstorming.contains("Ending the chat"),
        "brainstorming does not defer to the brief's Ending the chat"
    );
    let refine = skill("refine");
    assert!(
        refine.contains("When the user asks you to address the open items of a document"),
        "refine has no procedure for addressing open items"
    );
}

#[test]
fn every_step_skill_runs_the_dependents_check() {
    let brief = collapse(BRIEF);
    assert!(
        brief.contains("loom plan refs"),
        "brief lacks loom plan refs"
    );
    assert!(
        brief.contains(
            "Checked <n> documents; changed: <paths or none>; conflicts recorded: <paths or none>."
        ),
        "brief lacks the Checked line"
    );
    for name in ["refine", "section", "vision", "plan", "metaplan"] {
        assert!(
            skill(name).contains("loom plan refs"),
            "skills/{name}/SKILL.md lacks loom plan refs"
        );
    }
}

#[test]
fn a_dependent_outside_the_write_scope_is_a_conflict() {
    let brief = collapse(BRIEF);
    assert!(
        brief.contains("A document you may not edit stays as it is"),
        "brief does not keep a document outside the write scope as it is"
    );
    assert!(
        !brief.contains("A locked document stays as it is"),
        "brief limits the rule to locked documents"
    );
}
