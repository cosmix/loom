//! Frozen contracts of the `[models]` routing keys: merge, adjudication and
//! first-round reviewer resolution, and the changed built-in routing table.

use super::{
    resolve_adjudication_from, resolve_contract_writer_from, resolve_first_round_reviewer_from,
    resolve_from, resolve_merge_from, ModelsConfig,
};
use crate::models::dispute::{AdjudicationSlot, DisputeKind};
use crate::models::integrity::{EventKind, IntegrityEvent};
use crate::models::stage::StageType;
use crate::user_config::{parse_document, UserConfig};

fn pair(model: &str, effort: &str) -> (String, String) {
    (model.to_string(), effort.to_string())
}

fn project(body: &str) -> ModelsConfig {
    ModelsConfig::from_section_toml(body).expect("a valid [models] body")
}

fn merge(body: &str, attempt: u32) -> (String, String) {
    resolve_merge_from(&project(body), &UserConfig::default(), attempt)
}

#[test]
fn merge_model_reads_config() {
    assert_eq!(
        merge("merge_model = \"haiku\"\nmerge_effort = \"low\"\n", 1),
        pair("haiku", "low"),
        "the project merge keys must reach the first attempt"
    );
    assert_eq!(merge("", 0), pair("sonnet", "medium"));
    assert_eq!(merge("", 1), pair("sonnet", "medium"));

    let user = parse_document("[models]\nmerge_model = \"haiku\"\n").expect("a valid user config");
    assert_eq!(
        resolve_merge_from(&ModelsConfig::default(), &user, 1),
        pair("haiku", "medium"),
        "the user tier's merge_model must reach the resolver"
    );
}

#[test]
fn merge_retry_escalates() {
    assert_eq!(merge("", 2), pair("opus", "high"));
    assert_eq!(merge("", 5), pair("opus", "high"));
    assert_eq!(
        merge("merge_model = \"haiku\"\n", 2),
        pair("opus", "high"),
        "a retry never runs below opus"
    );
    assert_eq!(
        merge("merge_model = \"fable\"\n", 2),
        pair("fable", "high"),
        "a retry keeps a configured model above opus"
    );
    assert_eq!(
        merge("merge_effort = \"xhigh\"\n", 2),
        pair("opus", "xhigh"),
        "a retry keeps a configured effort above high"
    );
}

fn event(kind: EventKind) -> IntegrityEvent {
    IntegrityEvent {
        id: format!("TI-{kind:?}"),
        kind,
        language: None,
        path: None,
        base: None,
        current: None,
        current_sha256: None,
        detail: Vec::new(),
    }
}

fn integrity(kinds: &[EventKind]) -> DisputeKind {
    let evidence: Vec<IntegrityEvent> = kinds.iter().map(|kind| event(*kind)).collect();
    DisputeKind::Integrity {
        event_ids: evidence.iter().map(|event| event.id.clone()).collect(),
        evidence,
    }
}

#[test]
fn adjudication_slot_needs_only_assertion_edits() {
    let edit = EventKind::AssertionEdit;
    let only_edits = integrity(&[edit, edit]);
    assert_eq!(
        only_edits.adjudication_slot(),
        AdjudicationSlot::AssertionEdit
    );

    let general = [
        (
            "an edit beside a ratchet",
            integrity(&[edit, EventKind::Ratchet]),
        ),
        (
            "an edit beside a lost declaration",
            integrity(&[edit, EventKind::DeclTotal]),
        ),
        ("empty evidence", integrity(&[])),
        (
            "a findings dispute",
            DisputeKind::Findings {
                finding_ids: Vec::new(),
                evidence: Vec::new(),
            },
        ),
    ];
    for (label, kind) in general {
        assert_eq!(
            kind.adjudication_slot(),
            AdjudicationSlot::General,
            "{label} must be judged on the general slot"
        );
    }
}

fn adjudication(body: &str, slot: AdjudicationSlot) -> (String, String) {
    resolve_adjudication_from(&project(body), &UserConfig::default(), slot)
}

#[test]
fn adjudication_keys_reach_their_slot() {
    let both = "adjudication_model = \"haiku\"\nadjudication_effort = \"low\"\n\
                adjudication_edit_model = \"fable\"\nadjudication_edit_effort = \"xhigh\"\n";
    assert_eq!(
        adjudication(both, AdjudicationSlot::General),
        pair("haiku", "low")
    );
    assert_eq!(
        adjudication(both, AdjudicationSlot::AssertionEdit),
        pair("fable", "xhigh")
    );

    let general_only = "adjudication_model = \"fable\"\n";
    assert_eq!(
        adjudication(general_only, AdjudicationSlot::General),
        pair("fable", "high")
    );
    assert_eq!(
        adjudication(general_only, AdjudicationSlot::AssertionEdit),
        pair("sonnet", "medium"),
        "the edit slot never falls back to the general keys"
    );

    assert_eq!(
        adjudication("", AdjudicationSlot::General),
        pair("opus", "high")
    );
    assert_eq!(
        adjudication("", AdjudicationSlot::AssertionEdit),
        pair("sonnet", "medium")
    );
}

fn reviewer(body: &str, stage_type: Option<StageType>) -> (String, String) {
    resolve_first_round_reviewer_from(&project(body), &UserConfig::default(), stage_type)
}

#[test]
fn standard_reviewer_key_stays_in_standard_stages() {
    let standard_key = "standard_code_reviewer_model = \"haiku\"\n";
    assert_eq!(
        reviewer(standard_key, Some(StageType::Standard)),
        pair("haiku", "high")
    );
    assert_eq!(
        reviewer(standard_key, Some(StageType::IntegrationVerify)),
        pair("opus", "high"),
        "the standard-stage key must not reach an integration-verify reviewer"
    );
    assert_eq!(reviewer(standard_key, None), pair("opus", "high"));

    assert_eq!(
        reviewer(
            "code_reviewer_model = \"sonnet\"\n",
            Some(StageType::Standard)
        ),
        pair("sonnet", "high"),
        "an unset standard key inherits the resolved code_reviewer_model"
    );
}

#[test]
fn reviewer_efforts_fall_back_to_the_reviewer_effort() {
    let first = Some(StageType::Standard);
    let generic = "code_reviewer_effort = \"low\"\n";
    assert_eq!(reviewer(generic, first), pair("opus", "low"));
    let own = "code_reviewer_effort = \"low\"\nstandard_code_reviewer_effort = \"max\"\n";
    assert_eq!(reviewer(own, first), pair("opus", "max"));
    assert_eq!(reviewer(own, None), pair("opus", "low"));

    let user = parse_document("[models]\nstandard_code_reviewer_effort = \"medium\"\n").unwrap();
    assert_eq!(
        resolve_first_round_reviewer_from(&project(generic), &user, first),
        pair("opus", "medium")
    );
    let dir = tempfile::tempdir().unwrap();
    let followup = |body: &str| {
        std::fs::write(dir.path().join("config.toml"), format!("[models]\n{body}")).unwrap();
        super::resolve_code_reviewer_followup_model_effort(Some(dir.path())).unwrap()
    };
    assert_eq!(followup(generic), pair("sonnet", "low"));
    let own = "code_reviewer_effort = \"low\"\ncode_reviewer_followup_effort = \"xhigh\"\n";
    assert_eq!(followup(own), pair("sonnet", "xhigh"));
}

#[test]
fn built_ins_follow_the_routing_table() {
    let project = ModelsConfig::default();
    let user = UserConfig::default();
    let cases = [
        (StageType::Standard, pair("sonnet", "medium")),
        (StageType::Knowledge, pair("opus", "medium")),
        (StageType::KnowledgeDistill, pair("sonnet", "medium")),
        (StageType::IntegrationVerify, pair("opus", "high")),
    ];
    for (stage_type, expected) in cases {
        assert_eq!(
            resolve_from(&project, &user, stage_type, None, None),
            expected,
            "built-in for {stage_type:?}"
        );
    }
    assert_eq!(
        resolve_contract_writer_from(&project, &user),
        pair("opus", "high")
    );
}
