//! Refuse a knowledge diff on a stage whose type may not write knowledge.

use anyhow::anyhow;

use crate::models::stage::{Stage, StageType};

const LISTED_PATHS: usize = 8;

/// The completion error for a `stage` whose branch changes the knowledge
/// `paths` against `target`. It names the ways out: the refused session cannot
/// revert them itself.
pub(super) fn knowledge_scope_refusal(
    stage: &Stage,
    target: &str,
    paths: &[String],
) -> anyhow::Error {
    let id = &stage.id;
    let kind = match stage.stage_type {
        StageType::Standard => "standard",
        StageType::IntegrationVerify => "integration-verify",
        StageType::Knowledge => "knowledge",
        StageType::KnowledgeDistill => "knowledge-distill",
    };
    let paths = listed(paths);
    anyhow!(
        "stage '{id}' is a {kind} stage, and only knowledge and knowledge-distill stages write \
         knowledge (project rule 12). Its branch changes knowledge file(s): {paths}. This \
         session's sandbox cannot write that directory, so the change came from a worker outside \
         the sandbox (a native Codex worker) or from before the rule. Have such a worker revert \
         it (`git checkout {target} -- <path>`, or `git rm` for an added file) and commit, then \
         run `loom stage complete {id}` again; if none can, run `loom stage block {id} \
         \"knowledge files changed outside the sandbox: {paths}\"`. Record what you found as a \
         memory instead: `loom memory note \"stale-knowledge: <file>#<heading> claims X; the \
         tree does Y (file:line). Correction: <text>\"`; knowledge-distill applies it. This \
         check is not a criterion, so `loom stage dispute-criteria` does not apply. If the plan \
         needs this stage to write knowledge, the stage is mis-typed: block it and a person \
         amends the plan."
    )
}

fn listed(paths: &[String]) -> String {
    let shown = paths[..paths.len().min(LISTED_PATHS)].join(", ");
    match paths.len().saturating_sub(LISTED_PATHS) {
        0 => shown,
        more => format!("{shown}, and {more} more"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_eight_paths_and_counts_the_rest() {
        let paths: Vec<String> = (0..10).map(|n| format!("k/{n}.md")).collect();
        assert_eq!(listed(&paths[..1]), "k/0.md");
        assert!(listed(&paths[..8]).ends_with("k/7.md"));
        assert!(listed(&paths).ends_with("k/7.md, and 2 more"));
    }
}
