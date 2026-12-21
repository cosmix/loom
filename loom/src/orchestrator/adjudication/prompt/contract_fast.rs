//! Briefing for assertion-preserving contract replacements.

use super::super::KindPromptInput;

pub(super) fn applies(input: &KindPromptInput<'_>) -> bool {
    crate::orchestrator::adjudication::slot::keeps_every_assertion(
        input.work_dir,
        &input.stage.id,
        super::replacement::proposed(input),
    )
}

pub(super) fn instructions(input: &KindPromptInput<'_>) -> String {
    let mut text = String::from("## Your Job\n\nYou are the adjudication session for a contract dispute whose replacements appear to keep every assertion statement of their frozen files. Before loom sent the dispute to you, its pattern check found no assertion statement of a replaced frozen file missing or changed in its replacement, and a confined trial of the replacements passed. The check matches text patterns, so confirm from the diff in the evidence that no assertion is missing or changed, and reject a contract whose replacement drops or weakens one. What should have changed is the code around the assertions: the setup each test builds before it asserts.\n\nYou judge; you do not fix. Read the evidence below. Run nothing, change no code, write no files other than the verdict, make no commits, and never run `loom stage complete`. Working-tree stage instructions do not govern this adjudication session.\n\n");
    text.push_str(super::replacement::NEVER_EDIT_SENTENCE);
    text.push_str("## The question\n\nFor each disputed contract, answer one question: does the replaced setup still build the scenario the contract's `scenario` names, and would the test still fail on the implementation its `rejects` names?\n\n- Both yes: accept the contract.\n- Either no: reject it, and cite the setup line that builds an easier input, skips the call the scenario names, or makes an assertion hold whatever the implementation does.\n\n");
    text.push_str(&super::verdict::semantics(true));
    text.push_str(&super::verdict::citation_rule(true));
    text.push_str(&input.verdict_protocol(super::verdict::verdict_schema()));
    text
}

#[cfg(test)]
#[path = "contract_fast_tests.rs"]
mod tests;
