//! The tool-route denies and the credential read denies of every session
//! kind's capsule: the tools that run in the Claude Code process outside the
//! Bash sandbox, and the files no session's Bash may read.

use super::*;
use crate::fs::permissions::state_root::{
    CODEX_AUTH_DENY_READ_PATH, CREDENTIAL_FILE_DENY_READ_PATHS,
};
use crate::models::session::SessionType;
use crate::orchestrator::terminal::launch::tests_session_settings::{
    checkout, default_sandbox, read_capsule, strings, write_capsule, ALL_KINDS,
};
use crate::orchestrator::terminal::launch::wrapper::{create_wrapper_script, WrapperSpec};
use crate::sandbox::MergedSandboxConfig;

const DENY_RULES: &str = "/permissions/deny";
const DENY_READ: &str = "/sandbox/filesystem/denyRead";
const DENIED_TOOLS: [&str; 7] = [
    "LSP",
    "RemoteTrigger",
    "CronCreate",
    "PushNotification",
    "Monitor",
    "PowerShell",
    "Workflow",
];

type KindSets = Vec<(SessionType, std::collections::BTreeSet<String>)>;

/// Every session kind's capsule list at `pointer`, at the checkout and the
/// worktree.
fn capsule_sets(pointer: &str) -> KindSets {
    capsule_sets_of(&default_sandbox(), pointer)
}

/// [`capsule_sets`] under `sandbox`.
fn capsule_sets_of(sandbox: &MergedSandboxConfig, pointer: &str) -> KindSets {
    let checkout = checkout();
    let hooks = checkout.hooks_dir.clone();
    let mut sets = Vec::new();
    for kind in ALL_KINDS.into_iter().chain([SessionType::Contract]) {
        for cwd in [&checkout.repo, &checkout.worktree] {
            let id = format!("route-{kind}-{}", sets.len());
            let path = write_capsule(&checkout, &id, kind, cwd, sandbox, Some(&hooks)).unwrap();
            sets.push((kind, strings(&read_capsule(&path), pointer)));
        }
    }
    sets
}

/// Every session kind's `/permissions/deny`.
fn all_deny_sets() -> KindSets {
    capsule_sets(DENY_RULES)
}

#[test]
fn every_kind_denies_the_tool_routes_outside_the_bash_sandbox() {
    for (kind, deny) in all_deny_sets() {
        for tool in DENIED_TOOLS {
            assert!(deny.contains(tool), "{kind} must deny {tool}: {deny:?}");
        }
    }
}

#[test]
fn the_agent_team_web_and_core_tools_stay_allowed() {
    let kept = [
        "SendMessage",
        "ListAgents",
        "WebFetch",
        "WebSearch",
        "Bash",
        "Read",
        "Edit",
        "Agent",
    ];
    // The web tools are allowed only when the stage opts in.
    let mut sandbox = default_sandbox();
    sandbox.network.allowed_domains = vec!["docs.rs".to_string()];
    sandbox.network.web_tools = ["WebFetch(domain:docs.rs)", "WebSearch"]
        .map(String::from)
        .to_vec();
    for (kind, deny) in capsule_sets_of(&sandbox, DENY_RULES) {
        for tool in kept {
            assert!(!deny.contains(tool), "{kind} must not deny {tool}");
        }
        assert!(
            !deny.iter().any(|rule| rule.starts_with("Read(")),
            "{kind} must carry no Read( deny: {deny:?}"
        );
    }
}

#[test]
fn every_kind_denies_the_web_tools_without_an_opt_in() {
    for (kind, deny) in all_deny_sets() {
        for tool in ["WebFetch", "WebSearch"] {
            assert!(deny.contains(tool), "{kind} must deny {tool}: {deny:?}");
        }
    }
}

#[test]
fn no_capsule_denies_the_peer_session_tools() {
    for (kind, deny) in all_deny_sets() {
        for tool in ["SendMessage", "ListAgents"] {
            assert!(!deny.contains(tool), "{kind} must not deny {tool}");
        }
    }
}

/// The reason the peer-session tools stay allowed.
#[test]
fn every_kinds_wrapper_enables_agent_teams() {
    for kind in ALL_KINDS.into_iter().chain([SessionType::Contract]) {
        let temp = tempfile::TempDir::new().unwrap();
        let wrapper = create_wrapper_script(&WrapperSpec {
            work_dir: temp.path(),
            pid_key: "loom-teams",
            stage_id: "teams",
            session_id: "session-teams",
            claude_cmd: "claude",
            working_dir: None,
            kind,
            context_ceiling_tokens: 150_000,
        })
        .unwrap();
        let script = std::fs::read_to_string(wrapper).unwrap();
        assert!(
            script.contains("CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1"),
            "{kind}: {script}"
        );
    }
}

#[test]
fn a_licensed_stage_session_keeps_the_workflow_tool() {
    let checkout = checkout();
    let sandbox = default_sandbox();
    let scratch_dir = checkout.scratch_root.join("route-licensed");
    let surfaces = crate::sandbox::control_surfaces::ControlSurfaces::new(
        &checkout.work_dir,
        Some(&checkout.scratch_root),
        &[],
        Some(&checkout.home),
    );
    let path = write_session_capsule(&CapsuleRequest {
        kind: SessionType::Stage,
        session_id: "route-licensed",
        sandbox: &sandbox,
        cwd: &checkout.worktree,
        work_dir: &checkout.work_dir,
        repo_root: &checkout.repo,
        hooks_dir: Some(&checkout.hooks_dir),
        loom_bin: std::path::Path::new("/opt/loom/bin/loom"),
        scratch_dir: &scratch_dir,
        surfaces: &surfaces,
        writable_roots: &[],
        python3: None,
        python_hooks: &[],
        socket_scan_root: &checkout.tmp_root,
        workflow_licensed: true,
        contract_paths: Default::default(),
    })
    .unwrap();
    let deny = strings(&read_capsule(&path), DENY_RULES);
    assert!(!deny.contains("Workflow"), "{deny:?}");
    for tool in &DENIED_TOOLS[..4] {
        assert!(deny.contains(*tool), "{tool} must stay denied: {deny:?}");
    }
}

/// The bubblewrap probe checks one kind and skips without user namespaces;
/// this reads the emitted list for every kind. Membership is exact: the
/// capsule spells each path as the constant does.
#[test]
fn every_kind_denies_reading_the_credential_files_and_the_codex_auth_file() {
    let entries: Vec<&str> = CREDENTIAL_FILE_DENY_READ_PATHS
        .into_iter()
        .chain([CODEX_AUTH_DENY_READ_PATH])
        .collect();
    assert_eq!(entries.len(), 10, "{entries:?}");
    for (kind, deny_read) in capsule_sets(DENY_READ) {
        for entry in &entries {
            assert!(
                deny_read.contains(*entry),
                "{kind} must deny reading {entry}: {deny_read:?}"
            );
        }
    }
}
