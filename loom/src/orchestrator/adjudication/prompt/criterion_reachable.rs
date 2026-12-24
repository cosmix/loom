//! The briefing for a disputed `reachable` entry. It follows the acceptance
//! briefing (`criterion.rs`) and reuses its verdict rules, its reading of the
//! run and its evidence sections; "the criterion" in that shared text means
//! the disputed entry. What differs is the entry (a symbol and the caller it
//! must be reached from), how to observe it in the source graph, and what a
//! verdict may do to it.

use std::path::Path;

use super::criterion::{
    index_list, judge_every_failing, judge_not_fix, push_dispute_header, push_entry_list,
    push_failure_context, push_plan_and_listing, run_before_judging, schema_json, verdict_rules,
    what_the_run_decides, worktree_gone_warning, PATCHES_RULE,
};
use super::criterion_entry::owner_site;
use super::{KindPromptInput, Prompt};
use crate::fs::stage_store::load_stage;
use crate::models::dispute::CriterionField;
use crate::plan::schema::ReachableCheck;
use crate::testrun::command::shell_quote;

/// The noun the shared text pluralises or repeats for this list.
const NOUN: &str = "reachable entry";

/// When an entry passes, and which edges an origin cannot sit above.
pub(super) const GRAPH_RULES: &str = "\
A reachable entry passes when the source graph has a path of resolved call,
reference, implements, extends, contains or import edges from a node named
exactly `from` to a node named exactly `symbol`. The graph does not bind an
import of the project's own package by name, a module-qualified call, a handler
stored in a table or a call through a trait object, so an origin above such an
edge cannot pass: the remedy is an origin `loom map --impact <symbol>` lists.\n\n";

/// The disputed list and where it came from.
struct Disputed<'a> {
    /// The disputed entries' 0-based indices into the list.
    indices: &'a [usize],
    /// The completed stage that owns the list, when the integration-verify
    /// stage disputes an entry its aggregated re-verification failed.
    owner: Option<&'a str>,
    /// The whole list.
    entries: Vec<ReachableCheck>,
}

/// The briefing for reachable entries `indices` (0-based) of the stage's
/// `reachable`, or of `owner`'s. An owner that cannot be read degrades to an
/// empty list, so every index reads as gone.
pub(super) fn build_reachable(
    input: &KindPromptInput<'_>,
    plan_path: &Path,
    indices: &[usize],
    owner: Option<&str>,
) -> Prompt {
    let owner_stage = owner.and_then(|id| load_stage(id, input.work_dir).ok());
    let entries = match (owner, &owner_stage) {
        (None, _) => input.stage.reachable.clone(),
        (Some(_), Some(owner_stage)) => owner_stage.reachable.clone(),
        (Some(_), None) => Vec::new(),
    };
    let site = owner_stage.as_ref().map(|o| owner_site(input.site, o));
    let observed = KindPromptInput {
        site: site.as_ref().unwrap_or(input.site),
        ..*input
    };
    let disputed = Disputed {
        indices,
        owner,
        entries,
    };
    Prompt {
        instructions: build_instructions(&observed, &disputed),
        evidence: build_evidence(&observed, plan_path, &disputed),
    }
}

/// What the session is for, how to observe the entries, and what each verdict
/// means.
fn build_instructions(input: &KindPromptInput<'_>, disputed: &Disputed<'_>) -> String {
    let whose = match disputed.owner {
        Some(owner) => format!("stage '{owner}''s"),
        None => "the stage's".to_string(),
    };
    let mut s = String::from("## Your Job\n\n");
    s.push_str(&format!(
        "You are the adjudication session for the disputed reachable entries: entries {} of\n\
         {whose} `reachable` list. The stage agent says no correct work can satisfy them.\n\
         You decide, entry by entry, whether that is so. Below, \"the criterion\" means\n\
         each disputed {NOUN}.\n\n",
        index_list(disputed.indices)
    ));
    s.push_str(&judge_not_fix());
    s.push_str(&run_the_entries(input, disputed));
    s.push_str(&verdict_rules(&input.stage.id));
    s.push_str(&input.verdict_protocol(&verdict_schema()));
    s
}

/// Step 1: run the stage's checks, then search the graph for each disputed
/// entry's two ends.
fn run_the_entries(input: &KindPromptInput<'_>, disputed: &Disputed<'_>) -> String {
    let site = input.site;
    let path = shell_quote(&site.path.to_string_lossy());
    let mut s = String::from("## Step 1 — RUN THE REACHABLE ENTRIES\n\n");
    s.push_str(&run_before_judging());
    s.push_str(&format!(
        "Run `loom check {} --no-cache` from {path} and read its `[reachable n]` lines\n\
         (an integration-verify stage prints them as `stage '<owner>': [reachable n]`);\n\
         run it again while its first line reads `Host job: requested` or `pending`.\n\n",
        input.stage.id
    ));
    s.push_str(&judge_every_failing(NOUN));
    for &index in disputed.indices {
        match disputed.entries.get(index) {
            Some(entry) => s.push_str(&entry_commands(index, &path, entry)),
            None => s.push_str(&format!(
                "The reachable list no longer has an entry at index {index} — it may have\n\
                 been amended away since the dispute was filed. Say so, and patch nothing\n\
                 at that index.\n\n"
            )),
        }
    }
    s.push_str(GRAPH_RULES);
    s.push_str(&worktree_gone_warning(site));
    s.push_str(&what_the_run_decides());
    s
}

/// The graph searches for the two ends of reachable entry `index`, run from
/// `path` (already shell-quoted).
pub(super) fn entry_commands(index: usize, path: &str, entry: &ReachableCheck) -> String {
    format!(
        "```bash\n# reachable entry {index}\ncd {path}\nloom map --impact {}\n\
         loom map --find-all {}\n```\n\n",
        shell_quote(&entry.symbol),
        shell_quote(&entry.from)
    )
}

/// Step 1 of recording the verdict: the criterion schema with `field` pinned
/// to `reachable`, what a patch `value` is, and when a delete is accepted.
fn verdict_schema() -> String {
    let field = CriterionField::Reachable.as_str();
    let mut s = schema_json(&format!("\"{field}\""));
    s.push_str(&format!(
        "`field` must be `\"{field}\"`: a verdict on this dispute may amend only that\n\
         `{field}` list. A patch `value` is a YAML mapping\n\
         `{{symbol: <name>, from: <caller>, description: \"<what it proves>\"}}` with\n\
         optional `min_confidence` (0.0 to 1.0). Prefer `replace` with a `from` that\n\
         `loom map --impact <symbol>` lists. `delete` only when a test you cite in\n\
         `citations` executes the path from `from` to `symbol`; a delete without a\n\
         cited test file is sent back.\n\n"
    ));
    s.push_str(PATCHES_RULE);
    s
}

/// The dispute, the whole list with the disputed entries marked, what the
/// agent produced, and the plan and tree.
fn build_evidence(
    input: &KindPromptInput<'_>,
    plan_path: &Path,
    disputed: &Disputed<'_>,
) -> String {
    let mut header = format!(
        "Field: {}\nIndices: {}\n",
        CriterionField::Reachable.as_str(),
        index_list(disputed.indices)
    );
    if let Some(owner) = disputed.owner {
        header.push_str(&format!("Owner stage: {owner}\n"));
    }
    for &index in disputed.indices {
        if let Some(entry) = disputed.entries.get(index) {
            header.push_str(&format!(
                "Disputed {NOUN} {index}: symbol {}, from {} ({})\n",
                plain(&entry.symbol),
                plain(&entry.from),
                plain(&entry.description)
            ));
        }
    }
    let lines: Vec<String> = disputed.entries.iter().map(entry_line).collect();
    let mut u = String::new();
    push_dispute_header(&mut u, input, &header);
    push_entry_list(
        &mut u,
        "Stage reachable entries (all)",
        disputed.indices,
        &lines,
    );
    push_failure_context(&mut u, input.request, input.work_dir);
    let excerpt_stage = disputed.owner.unwrap_or(&input.stage.id);
    push_plan_and_listing(&mut u, input, plan_path, excerpt_stage, "Plan stage source");
    u
}

/// A reachable entry as one line of the evidence's list.
pub(super) fn entry_line(entry: &ReachableCheck) -> String {
    format!(
        "{} from {}: {}",
        entry.symbol, entry.from, entry.description
    )
}

/// `text` with each backtick read as `'`.
fn plain(text: &str) -> String {
    text.replace('`', "'")
}
