//! Tests for agent-type inference and synthetic-model filtering.

use super::*;
use crate::commands::usage::transcript::{Entry, Request, UserEntry};
use crate::provider_data::claude::ClaudeUsage;

fn user_entry(text: &str) -> UserEntry {
    UserEntry {
        timestamp: chrono::Utc::now(),
        tool_use_id: None,
        text: text.to_owned(),
    }
}

fn request(model: &str) -> Request {
    Request {
        message_id: None,
        timestamp: chrono::Utc::now(),
        model: model.to_owned(),
        usage: ClaudeUsage::default(),
        tool_uses: Vec::new(),
        thinking_chars: 0,
        text_chars: 0,
        normalization: Default::default(),
    }
}

pub(super) fn transcript(
    scope: Scope,
    session_id: &str,
    prompt: Option<&str>,
    models: &[&str],
) -> Transcript {
    Transcript {
        path: std::path::PathBuf::from("test.jsonl"),
        scope,
        project_slug: "project".to_owned(),
        project_path: None,
        session_id: session_id.to_owned(),
        agent_id: Some("agent-1".to_owned()),
        agent_type: None,
        agent_type_from_sidecar: false,
        parent_agent_id: None,
        requested_model: None,
        stage_id: None,
        loom_session_id: None,
        first_user_entry: prompt.map(user_entry),
        rule5_preamble_in_hook_context: false,
        entries: models
            .iter()
            .map(|m| Entry::Assistant(Box::new(request(m))))
            .collect(),
        attachments: Vec::new(),
        diagnostics: Default::default(),
    }
}

/// The hook ledger records what Claude actually started. It must win over a
/// prompt that happens to quote a different known type in its prose.
#[test]
fn authoritative_ledger_type_wins_over_prompt_inference() {
    let mut transcript = transcript(
        Scope::Subagent,
        "session-1",
        Some("Ask loom-software-engineer to review this later."),
        &[],
    );
    transcript.agent_type = Some("loom-senior-software-engineer".to_owned());

    assert_eq!(agent_type(&transcript), "loom-senior-software-engineer");
}

// --- Defect 1: agent-type classification ------------------------------

/// The exact scenario that used to mislabel every senior-engineer spawn: the
/// prompt carries `skills/loom-orchestration/SKILL.md`'s Rule 6 coordinator preamble, which writes
/// "(loom-software-engineer = sonnet)" into every coordinator prompt
/// regardless of the coordinator's real type. That mention alone must never
/// be reported as `loom-software-engineer`.
#[test]
fn coordinator_boilerplate_alone_is_not_reported_as_the_sonnet_tier() {
    let prompt = concat!(
        "COORDINATOR ROLE - YOU ARE A SUBAGENT COORDINATING WORKERS (ONE LEVEL ONLY):\n",
        "- Spawn workers via the Task tool BY AGENT TYPE ",
        "(loom-software-engineer = sonnet); include the WORKER PREAMBLE as the ",
        "first lines of EVERY worker prompt\n",
    );
    let real_senior_engineer = transcript(Scope::Subagent, "session-1", Some(prompt), &[]);
    // Pin the exact outcome, not just "anything but the wrong answer": with
    // no other identifying text in the prompt, `unknown` is the only correct
    // answer a text-only classifier can give here (see `agent_type`'s doc).
    assert_eq!(agent_type(&real_senior_engineer), "unknown");
}

/// A plain, non-annotated mention still resolves normally -- the cost-
/// annotation exclusion must not swallow the ordinary case.
#[test]
fn plain_mention_without_cost_annotation_is_identified() {
    let transcript = transcript(
        Scope::Subagent,
        "session-1",
        Some("You are spawned as loom-software-engineer for this task."),
        &[],
    );
    assert_eq!(agent_type(&transcript), "loom-software-engineer");
}

/// The senior-engineer name is identified correctly on its own, with no
/// shorter name present to interfere.
#[test]
fn senior_engineer_name_is_recognized_on_its_own() {
    let transcript = transcript(
        Scope::Subagent,
        "session-1",
        Some("You are spawned as loom-senior-software-engineer for this task."),
        &[],
    );
    assert_eq!(agent_type(&transcript), "loom-senior-software-engineer");
}

/// Two genuinely distinct type names both present (e.g. a brief that quotes
/// more than one agent from the Rule 7 table) is real ambiguity: guessing
/// either one is worse than admitting the type is unknown.
#[test]
fn two_distinct_type_mentions_are_reported_unknown_rather_than_guessed() {
    let transcript = transcript(
        Scope::Subagent,
        "session-1",
        Some("Escalate to loom-advisor if this loom-code-reviewer pass finds nothing."),
        &[],
    );
    assert_eq!(agent_type(&transcript), "unknown");
}

#[test]
fn lead_engineer_mention_infers_its_type() {
    let transcript = transcript(
        Scope::Subagent,
        "session-1",
        Some("You are spawned as loom-lead-engineer to own the parser sub-system."),
        &[],
    );
    assert_eq!(agent_type(&transcript), "loom-lead-engineer");
}

#[test]
fn logic_prober_mention_infers_its_type() {
    let transcript = transcript(
        Scope::Subagent,
        "session-1",
        Some("You are spawned as loom-logic-prober for this task."),
        &[],
    );
    assert_eq!(agent_type(&transcript), "loom-logic-prober");
}

/// A prompt naming both the reviewer and the prober resolves to `unknown`, so a reviewer brief carrying the probe report must not name the prober.
#[test]
fn reviewer_prompt_naming_the_prober_is_ambiguous() {
    let transcript = transcript(
        Scope::Subagent,
        "session-1",
        Some("As loom-code-reviewer, judge the findings of loom-logic-prober."),
        &[],
    );
    assert_eq!(agent_type(&transcript), "unknown");
}

/// Delimiter anchoring: `loom-advisor` must not match as a prefix of the
/// longer, unrelated word `loom-advisory`.
#[test]
fn delimiter_anchoring_rejects_a_longer_identifier() {
    let transcript = transcript(
        Scope::Subagent,
        "session-1",
        Some("This is a loom-advisory-council decision, not one of the known agent types."),
        &[],
    );
    assert_eq!(agent_type(&transcript), "unknown");
}

/// `Explore` is deliberately not a candidate at all (see `KNOWN_AGENT_TYPES`'s
/// doc): ordinary task prose using the word must not be misread as an
/// identity mention, and must not collapse an otherwise-unambiguous mention
/// elsewhere in the same prompt down to `unknown`.
#[test]
fn ordinary_use_of_the_word_explore_does_not_interfere() {
    let transcript = transcript(
        Scope::Subagent,
        "session-1",
        Some("Explore the codebase first, then implement as a loom-software-engineer."),
        &[],
    );
    assert_eq!(agent_type(&transcript), "loom-software-engineer");
}

// --- Defect 2: synthetic model rows ------------------------------------

/// A parent session whose first request is a synthetic API-error row must
/// not latch `<synthetic>` as its model -- the first real model should win,
/// and a subagent's own real-model request should then score as a match.
#[test]
fn parent_models_skips_a_synthetic_first_request() {
    let main = transcript(
        Scope::Main,
        "session-1",
        None,
        &[SYNTHETIC_MODEL, "claude-sonnet-5-6"],
    );
    let parents = parent_models(&[main]);
    assert_eq!(
        parents.get("session-1").map(String::as_str),
        Some("claude-sonnet-5-6")
    );

    let sub = transcript(Scope::Subagent, "session-1", None, &["claude-sonnet-5-6"]);
    let subs: Vec<&Transcript> = vec![&sub];
    let index = SubagentIndex::new(std::slice::from_ref(&sub));
    let matches = parent_matches(&subs, &parents, &index);
    assert_eq!(matches.same, 1);
    assert_eq!(matches.different, 0);
}

/// A synthetic request inside a subagent transcript must not create a
/// phantom `<synthetic>` row in the agent/model breakdown.
#[test]
fn by_agent_model_excludes_synthetic_rows_from_grouping() {
    let sub = transcript(
        Scope::Subagent,
        "session-1",
        Some("You are spawned as loom-software-engineer for this task."),
        &[SYNTHETIC_MODEL, "claude-sonnet-5-6"],
    );
    let subs: Vec<&Transcript> = vec![&sub];
    let rows = by_agent_model(&subs);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].model, "claude-sonnet-5-6");
    assert_eq!(rows[0].requests, 1);
}

/// The under-500-output display also skips a synthetic first request when
/// picking which model to show for a tiny subagent.
#[test]
fn tiny_subagents_model_skips_a_synthetic_first_request() {
    let sub = transcript(
        Scope::Subagent,
        "session-1",
        None,
        &[SYNTHETIC_MODEL, "claude-sonnet-5-6"],
    );
    let subs: Vec<&Transcript> = vec![&sub];
    let tiny = tiny_subagents(&subs);
    assert_eq!(tiny.len(), 1);
    assert_eq!(tiny[0].model, "claude-sonnet-5-6");
}

// --- Window-filtering defect: `build` must skip a window-emptied file -----

/// A subagent transcript file the `--since` window filtered down to zero
/// in-window requests must not be counted, even though the file itself is
/// still present on disk.
#[test]
fn build_excludes_a_transcript_with_no_in_window_request() {
    let empty = transcript(Scope::Subagent, "session-1", None, &[]);
    let report = build(&[empty]);
    assert_eq!(report.subagent_transcripts, 0);
}

/// A subagent transcript with at least one in-window request is still
/// counted.
#[test]
fn build_counts_a_transcript_with_an_in_window_request() {
    let present = transcript(Scope::Subagent, "session-1", None, &["claude-sonnet-5-6"]);
    let report = build(&[present]);
    assert_eq!(report.subagent_transcripts, 1);
}

/// One agent type spawned with different requested models lands in one row
/// per requested model, so a model override is visible against what ran.
#[test]
fn requested_model_splits_rows_of_one_agent_type() {
    let mut sonnet = transcript(Scope::Subagent, "s", None, &["claude-sonnet-5-6"]);
    sonnet.agent_type = Some("loom-software-engineer".to_owned());
    sonnet.requested_model = Some("sonnet".to_owned());
    let mut ambiguous = transcript(Scope::Subagent, "s", None, &["claude-sonnet-5-6"]);
    ambiguous.agent_type = Some("loom-software-engineer".to_owned());
    ambiguous.requested_model = Some("ambiguous".to_owned());

    let rows = by_agent_model(&[&sonnet, &ambiguous]);

    let requested = rows
        .iter()
        .map(|row| row.requested_model.as_str())
        .collect::<Vec<_>>();
    assert_eq!(requested, ["ambiguous", "sonnet"]);
}

/// The divisor for whole cost per transcript: each row counts a transcript once
/// however many requests it made, and only the rows it has requests in.
#[test]
fn each_row_counts_its_transcripts_once() {
    let typed = |models: &[&str]| {
        let mut item = transcript(Scope::Subagent, "s", None, models);
        item.agent_type = Some("loom-software-engineer".to_owned());
        item
    };
    let long = typed(&[
        "claude-sonnet-5-6",
        "claude-sonnet-5-6",
        "claude-sonnet-5-6",
    ]);
    let short = typed(&["claude-sonnet-5-6"]);
    let cheap = typed(&["claude-haiku-5", "claude-haiku-5"]);

    let rows = by_agent_model(&[&long, &short, &cheap]);

    let counts = rows
        .iter()
        .map(|row| (row.model.as_str(), row.transcripts, row.requests))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        counts,
        [("claude-haiku-5", 1, 2), ("claude-sonnet-5-6", 2, 4)]
            .into_iter()
            .collect()
    );
    assert!(
        agent_model_line(&rows[0]).contains(" transcripts, "),
        "{}",
        agent_model_line(&rows[0])
    );
}

/// An agent type comes from the hook ledger, which a repository can write; an
/// OSC clipboard write in it must not reach the terminal from either table.
#[test]
fn rendered_agent_type_carries_no_escape_byte() {
    let hostile = "\u{1b}]52;c;x\u{7}";
    let tiny = TinySubagent {
        agent_type: hostile.to_owned(),
        agent_id: "agent-1".to_owned(),
        model: "claude-sonnet-5-6".to_owned(),
        output: 3,
        input: 5,
    };
    let mut sub = transcript(Scope::Subagent, "s", None, &["claude-sonnet-5-6"]);
    sub.agent_type = Some(hostile.to_owned());
    let rows = by_agent_model(&[&sub]);

    for line in [tiny_line(&tiny), agent_model_line(&rows[0])] {
        assert!(
            !line.contains('\u{1b}') && !line.contains('\u{7}'),
            "{line}"
        );
        assert!(line.contains("52;c;x"), "{line}");
    }
}
