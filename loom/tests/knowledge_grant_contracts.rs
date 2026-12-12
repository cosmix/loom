//! Contracts of knowledge write access: one decision from the stage type and
//! the session kind, spelled under the project's docs root, that reaches the
//! emitted settings as an OS deny and an `Edit` deny.

use loom::fs::docs_root::{names_knowledge_dir, DocsRoot};
use loom::models::session::SessionType;
use loom::models::stage::StageType;
use loom::plan::schema::{SandboxConfig, StageSandboxConfig};
use loom::sandbox::{
    generate_settings_json, knowledge_access, merge_config_for, KnowledgeAccess,
    MergedSandboxConfig,
};
use serde_json::Value;

const KNOWLEDGE_DIR: &str = "docs/loom/knowledge";
const KNOWLEDGE_GLOB: &str = "docs/loom/knowledge/**";

const STAGE_TYPES: [StageType; 4] = [
    StageType::Standard,
    StageType::IntegrationVerify,
    StageType::Knowledge,
    StageType::KnowledgeDistill,
];

const KINDS: [SessionType; 4] = [
    SessionType::Stage,
    SessionType::Merge,
    SessionType::Adjudication,
    SessionType::Contract,
];

/// A plan that authors the glob deny older plans carry.
fn plan() -> SandboxConfig {
    let mut plan = SandboxConfig::default();
    plan.filesystem.deny_write.push(KNOWLEDGE_GLOB.to_owned());
    plan
}

fn merged(stage_type: StageType, kind: SessionType) -> MergedSandboxConfig {
    let docs = DocsRoot::parse("docs").expect("docs is a valid docs root");
    let stage = StageSandboxConfig::default();
    merge_config_for(&plan(), &stage, stage_type, kind, &docs)
}

/// Whether a `(stage type, session kind)` pair may write the knowledge directory.
fn writes(stage_type: StageType, kind: SessionType) -> bool {
    let knowledge_stage = matches!(
        stage_type,
        StageType::Knowledge | StageType::KnowledgeDistill
    );
    kind == SessionType::Merge || (knowledge_stage && kind == SessionType::Stage)
}

/// The entries of `paths` that name a knowledge directory under any docs root.
fn knowledge_paths(paths: &[String]) -> Vec<&str> {
    let named = |path: &&str| names_knowledge_dir(path);
    paths.iter().map(|path| path.trim()).filter(named).collect()
}

fn strings(settings: &Value, pointer: &str) -> Vec<String> {
    let array = settings.pointer(pointer).and_then(Value::as_array);
    let items = array.into_iter().flatten().filter_map(Value::as_str);
    items.map(str::to_owned).collect()
}

/// The paths of the `Edit(<path>)` rules at `pointer` that name a knowledge directory.
fn knowledge_edit_rules(settings: &Value, pointer: &str) -> Vec<String> {
    let rules = strings(settings, pointer);
    let paths = rules
        .iter()
        .filter_map(|rule| rule.strip_prefix("Edit(")?.strip_suffix(')'));
    paths
        .filter(|path| names_knowledge_dir(path))
        .map(str::to_owned)
        .collect()
}

#[test]
fn knowledge_access_follows_the_stage_type_and_the_session_kind() {
    for stage_type in STAGE_TYPES {
        for kind in KINDS {
            let case = format!("{stage_type:?} stage, {kind} session");
            let config = merged(stage_type, kind);
            let deny = knowledge_paths(&config.filesystem.deny_write);
            let allow = knowledge_paths(&config.filesystem.allow_write);
            if writes(stage_type, kind) {
                let access = knowledge_access(stage_type, kind);
                assert_eq!(access, KnowledgeAccess::Write, "{case}");
                assert_eq!(allow, [KNOWLEDGE_GLOB], "{case}: allow_write");
                assert!(deny.is_empty(), "{case}: deny_write holds {deny:?}");
            } else {
                let access = knowledge_access(stage_type, kind);
                assert_eq!(access, KnowledgeAccess::ReadOnly, "{case}");
                assert_eq!(deny, [KNOWLEDGE_DIR], "{case}: deny_write");
                assert!(allow.is_empty(), "{case}: allow_write holds {allow:?}");
            }
        }
    }
}

/// The settings of a stage that may not write knowledge carry the bare
/// directory to the OS sandbox and an `Edit` deny over it, and no grant.
fn assert_denied_in_settings(settings: &Value, case: &str) {
    let deny_write = strings(settings, "/sandbox/filesystem/denyWrite");
    assert_eq!(
        knowledge_paths(&deny_write),
        [KNOWLEDGE_DIR],
        "{case}: denyWrite"
    );
    let edit = format!("Edit({KNOWLEDGE_DIR}/**)");
    let deny = strings(settings, "/permissions/deny");
    assert!(deny.contains(&edit), "{case}: {edit} missing from {deny:?}");
    let allow_write = strings(settings, "/sandbox/filesystem/allowWrite");
    let granted = knowledge_paths(&allow_write);
    assert!(granted.is_empty(), "{case}: allowWrite holds {granted:?}");
}

/// The settings of a session that writes knowledge grant the glob and deny it nowhere.
fn assert_granted_in_settings(settings: &Value, case: &str) {
    let allow_write = strings(settings, "/sandbox/filesystem/allowWrite");
    assert_eq!(
        knowledge_paths(&allow_write),
        [KNOWLEDGE_GLOB],
        "{case}: allowWrite"
    );
    let deny_write = strings(settings, "/sandbox/filesystem/denyWrite");
    let denied = knowledge_paths(&deny_write);
    assert!(denied.is_empty(), "{case}: denyWrite holds {denied:?}");
    let rules = knowledge_edit_rules(settings, "/permissions/deny");
    assert!(rules.is_empty(), "{case}: permissions.deny holds {rules:?}");
}

#[test]
fn the_knowledge_deny_reaches_the_emitted_settings() {
    for stage_type in [StageType::Standard, StageType::IntegrationVerify] {
        let settings = generate_settings_json(&merged(stage_type, SessionType::Stage));
        assert_denied_in_settings(&settings, &format!("{stage_type:?} stage"));
    }
    let distill = merged(StageType::KnowledgeDistill, SessionType::Stage);
    assert_granted_in_settings(&generate_settings_json(&distill), "KnowledgeDistill stage");

    // A config holding both halves keeps the grant: the emitter drops the deny.
    let mut both = distill;
    both.filesystem.deny_write.push(KNOWLEDGE_DIR.to_owned());
    let settings = generate_settings_json(&both);
    assert_granted_in_settings(&settings, "a config holding the grant and the deny");
}
