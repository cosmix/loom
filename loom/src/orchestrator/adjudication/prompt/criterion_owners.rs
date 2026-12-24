//! The briefing for one dispute over the wiring or reachable lists of several
//! completed stages. Each owner's disputed entries are observed and listed with
//! the single-owner helpers (`criterion_entry`, `criterion_reachable`); the
//! verdict carries one `stages` entry per owner it amends.

use std::path::Path;

use super::criterion::{
    index_list, judge_every_failing, judge_not_fix, push_dispute_header, push_entry_list,
    push_failure_context, push_plan_and_listing, run_before_judging, verdict_rules,
    what_the_run_decides, worktree_gone_warning, PATCHES_RULE,
};
use super::criterion_entry::{check_line, observe_check, owner_run_note, owner_site};
use super::criterion_reachable::{entry_commands, entry_line, GRAPH_RULES};
use super::sources::read_plan_excerpt;
use super::{fenced, KindPromptInput, Prompt};
use crate::fs::stage_store::load_stage;
use crate::models::dispute::{CriterionField, OwnerEntries};
use crate::testrun::command::shell_quote;

/// One owner's disputed entries, read from its stage file.
struct Owned<'a> {
    owner: &'a OwnerEntries,
    /// The whole list, one line per entry; empty when the owner cannot be read.
    lines: Vec<String>,
    /// Per disputed index, how to observe the entry; `None` when the index
    /// names no entry.
    observe: Vec<(usize, Option<String>)>,
}

/// The briefing for the `field` entries `owners` names; `field` is `Wiring` or
/// `Reachable`, the two lists a completed stage can be disputed over.
pub(super) fn build(
    input: &KindPromptInput<'_>,
    plan_path: &Path,
    field: CriterionField,
    owners: &[OwnerEntries],
) -> Prompt {
    let owned: Vec<Owned<'_>> = owners
        .iter()
        .map(|owner| read_owner(input, field, owner))
        .collect();
    Prompt {
        instructions: build_instructions(input, field, &owned),
        evidence: build_evidence(input, plan_path, field, &owned),
    }
}

fn read_owner<'a>(
    input: &KindPromptInput<'_>,
    field: CriterionField,
    owner: &'a OwnerEntries,
) -> Owned<'a> {
    let stage = load_stage(&owner.stage, input.work_dir).ok();
    let indices = &owner.criterion_indices;
    let (lines, observe) = match &stage {
        Some(stage) if field == CriterionField::Reachable => {
            let path = shell_quote(&owner_site(input.site, stage).path.to_string_lossy());
            let observe = indices.iter().map(|&i| {
                let entry = stage.reachable.get(i);
                (i, entry.map(|e| entry_commands(i, &path, e)))
            });
            let lines = stage.reachable.iter().map(entry_line).collect();
            (lines, observe.collect())
        }
        Some(stage) => {
            let site = owner_site(input.site, stage);
            let observed = KindPromptInput {
                site: &site,
                ..*input
            };
            let observe = indices.iter().map(|&i| {
                let check = stage.wiring.get(i);
                (i, check.map(|c| observe_check(&observed, c)))
            });
            let lines = stage.wiring.iter().map(check_line).collect();
            (lines, observe.collect())
        }
        None => (Vec::new(), indices.iter().map(|&i| (i, None)).collect()),
    };
    Owned {
        owner,
        lines,
        observe,
    }
}

/// `wiring check` or `reachable entry`.
fn noun(field: CriterionField) -> &'static str {
    match field {
        CriterionField::Reachable => "reachable entry",
        _ => "wiring check",
    }
}

fn build_instructions(
    input: &KindPromptInput<'_>,
    field: CriterionField,
    owned: &[Owned<'_>],
) -> String {
    let noun = noun(field);
    let names: Vec<String> = owned
        .iter()
        .map(|o| format!("'{}'", o.owner.stage))
        .collect();
    let mut s = format!(
        "## Your Job\n\n\
         You are the adjudication session for one dispute over the `{}` lists of\n\
         completed stages {}. The stage agent says each disputed {noun} is\n\
         itself wrong. One cause may explain them all (a rename, a moved file): look for\n\
         it, then judge each entry on its own evidence and amend every one that is\n\
         wrong in this one verdict. Below, \"the criterion\" means each disputed\n\
         {noun}.\n\n",
        field.as_str(),
        names.join(", ")
    );
    s.push_str(&judge_not_fix());
    s.push_str("## Step 1 — RUN THE DISPUTED ENTRIES\n\n");
    s.push_str(&run_before_judging());
    push_observations(&mut s, input, field, owned);
    s.push_str(&worktree_gone_warning(input.site));
    s.push_str(&what_the_run_decides());
    s.push_str(&verdict_rules(&input.stage.id));
    s.push_str(&input.verdict_protocol(&verdict_schema(field, owned)));
    s
}

/// How to observe each owner's disputed entries.
fn push_observations(
    s: &mut String,
    input: &KindPromptInput<'_>,
    field: CriterionField,
    owned: &[Owned<'_>],
) {
    let reachable = field == CriterionField::Reachable;
    if reachable {
        s.push_str(&format!(
            "Run `loom check {} --no-cache` from {} and read its\n\
             `stage '<owner>': [reachable n]` lines; run it again while its first line\n\
             reads `Host job: requested` or `pending`.\n\n",
            input.stage.id,
            shell_quote(&input.site.path.to_string_lossy())
        ));
        s.push_str(&judge_every_failing(noun(field)));
    }
    for owned in owned {
        let id = &owned.owner.stage;
        s.push_str(&format!("### Stage '{id}'\n\n"));
        if !reachable {
            s.push_str(&owner_run_note(&input.stage.id, id));
        }
        for (index, observe) in &owned.observe {
            match observe {
                Some(observe) => {
                    s.push_str(&format!("Disputed {} {index}:\n\n", noun(field)));
                    s.push_str(observe);
                }
                None => s.push_str(&format!(
                    "Stage '{id}' no longer has a {} at index {index}. Say so, and patch\n\
                     nothing at that index.\n\n",
                    noun(field)
                )),
            }
        }
    }
    if reachable {
        s.push_str(GRAPH_RULES);
    }
}

/// The verdict JSON: one `stages` entry per amended owner.
fn verdict_schema(field: CriterionField, owned: &[Owned<'_>]) -> String {
    let stages: Vec<String> = owned
        .iter()
        .map(|o| {
            format!(
                "      {{ \"stage\": \"{}\", \"patches\": [ {{ \"op\": \"replace\"|\"insert\"|\"delete\", \
                 \"index\": <0-based>, \"value\": \"<YAML; omit for delete>\" }}, ... ] }}",
                o.owner.stage
            )
        })
        .collect();
    let value = match field {
        CriterionField::Reachable => {
            "a `ReachableCheck` (keys `symbol`, `from`, `description`, optional \
             `min_confidence`). `delete` only with a cited test file that executes the path"
        }
        _ => "a `WiringCheck` (keys `source`, `pattern`, `description`, optional `literal`)",
    };
    let field = field.as_str();
    format!(
        "```json\n{{\n  \"verdict\": \"accept\"|\"reject\"|\"needs-more-evidence\",\n  \
         \"reasoning\": \"...\" (required on accept/reject),\n  \
         \"citations\": [ {{file, line?, excerpt, claim}}, ... ] (accept/reject; >=1),\n  \
         \"plan_patch\": {{ (accept only)\n    \"field\": \"{field}\",\n    \"stages\": [\n\
         {}\n    ],\n    \"reason\": \"<why the entries are wrong>\"\n  }},\n  \
         \"questions\": [\"...\", ...] (needs-more-evidence; >=1)\n}}\n```\n\n\
         `field` must be `\"{field}\"`. List one `stages` entry per stage you amend and omit\n\
         a stage whose entries stand. A patch carries no `stage` key. `index` is a 0-based\n\
         index into that stage's `{field}` list, and `value` is YAML text for {value}.\n\n\
         {PATCHES_RULE}",
        stages.join(",\n")
    )
}

fn build_evidence(
    input: &KindPromptInput<'_>,
    plan_path: &Path,
    field: CriterionField,
    owned: &[Owned<'_>],
) -> String {
    let mut header = format!("Field: {}\n", field.as_str());
    for owned in owned {
        let owner = owned.owner;
        header.push_str(&format!(
            "Owner stage: {}, indices: {}\n",
            owner.stage,
            index_list(&owner.criterion_indices)
        ));
    }
    let mut u = String::new();
    push_dispute_header(&mut u, input, &header);
    for owned in owned {
        let heading = format!("Stage '{}' {} list (all)", owned.owner.stage, noun(field));
        push_entry_list(
            &mut u,
            &heading,
            &owned.owner.criterion_indices,
            &owned.lines,
        );
    }
    push_failure_context(&mut u, input.request, input.work_dir);
    push_plan_sources(&mut u, input, plan_path, owned);
    u
}

/// Each owner's plan block, then the tree listing once.
fn push_plan_sources(
    u: &mut String,
    input: &KindPromptInput<'_>,
    plan_path: &Path,
    owned: &[Owned<'_>],
) {
    let Some((last, others)) = owned.split_last() else {
        return;
    };
    for owned in others {
        let id = &owned.owner.stage;
        let excerpt = read_plan_excerpt(plan_path, id)
            .unwrap_or_else(|_| "(plan file not available)".to_string());
        u.push_str(&format!(
            "## Plan stage source of '{id}' (from plan file)\n\n"
        ));
        u.push_str(&fenced("yaml", &excerpt));
    }
    let heading = format!("Plan stage source of '{}'", last.owner.stage);
    push_plan_and_listing(u, input, plan_path, &last.owner.stage, &heading);
}
