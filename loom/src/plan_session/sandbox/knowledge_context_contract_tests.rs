//! Contracts for `loom knowledge context` in authoring sessions: it runs without a
//! prompt in team, kickoff and hosted scopes, every other knowledge subcommand still
//! asks, and the asks follow the clap definition.

use std::fs;
use std::path::Path;

use anyhow::Result;
use clap::CommandFactory;
use serde_json::Value;

use super::tests_kinds::Fixture;
use super::{build_settings, SandboxInputs};
use crate::fs::docs_root::DocsRoot;
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::scope::writes::{self, WriteGrant};
use crate::plan_session::scope::{self, KickoffGrant, KickoffScope, KickoffSize, SessionScope};
use crate::planning::paths::LockedSet;

const CONTEXT_ALLOW: &str = "Bash(loom knowledge context *)";
const BROAD_ASK: &str = "Bash(loom knowledge *)";

struct Rules {
    label: &'static str,
    allow: Vec<String>,
    ask: Vec<String>,
}

fn strings(settings: &Value, pointer: &str) -> Vec<String> {
    let list = settings.pointer(pointer).and_then(Value::as_array).unwrap();
    list.iter()
        .map(|item| item.as_str().unwrap().to_owned())
        .collect()
}

fn rules(label: &'static str, settings: &Value) -> Rules {
    Rules {
        label,
        allow: strings(settings, "/permissions/allow"),
        ask: strings(settings, "/permissions/ask"),
    }
}

fn team_scope() -> Result<SessionScope> {
    SessionScope::team(
        vec!["doc/product/new/section_1.md".into()],
        Vec::new(),
        &DocsRoot::default(),
    )
}

/// Builds an authoring session in its own session directory, as `tests_scope.rs` does.
fn scoped(scope_value: &SessionScope) -> Result<Value> {
    let f = Fixture::new();
    let dir = SessionDir::new(f.runtime.sessions.join("scoped"));
    fs::create_dir_all(dir.path())?;
    scope::write(&dir, scope_value)?;
    let inputs = SandboxInputs {
        project_root: &f.root,
        runtime: &f.runtime,
        session_dir: &dir,
        kind: &SessionKind::Authoring,
        loom_bin: Path::new("/usr/bin/loom"),
        home: &f.home,
        sandbox: true,
    };
    build_settings(&inputs, &LockedSet::scan(&f.root)?, &[])
}

/// A hosted session (one with a write grant) in team scope, as `tests_hosted.rs` does.
fn hosted() -> Result<Value> {
    let f = Fixture::new();
    let grant = WriteGrant {
        features: vec!["alpha".to_owned()],
        standalone: false,
    };
    writes::write(&f.session, &grant)?;
    scope::write(&f.session, &team_scope()?)?;
    f.build(&SessionKind::Authoring, &[])
}

fn kickoff(grant: Option<KickoffGrant>) -> SessionScope {
    SessionScope::Kickoff(KickoffScope {
        size: KickoffSize::Feature,
        existing: Vec::new(),
        grant,
    })
}

fn every_scope() -> Result<Vec<Rules>> {
    let confirmed = kickoff(Some(KickoffGrant {
        size: KickoffSize::Feature,
        name: "new-feature".to_owned(),
    }));
    Ok(vec![
        rules("team", &scoped(&team_scope()?)?),
        rules("unconfirmed kickoff", &scoped(&kickoff(None))?),
        rules("confirmed kickoff", &scoped(&confirmed)?),
        rules("hosted", &hosted()?),
    ])
}

/// The `loom knowledge` clap command, unbuilt so clap adds no `help` subcommand.
fn knowledge_command() -> clap::Command {
    crate::cli::Cli::command()
        .find_subcommand("knowledge")
        .expect("the CLI defines `loom knowledge`")
        .clone()
}

#[test]
fn knowledge_context_needs_no_prompt_in_any_authoring_scope() -> Result<()> {
    let command = "loom knowledge context --query q";
    for scope in every_scope()? {
        let label = scope.label;
        assert!(
            scope.allow.iter().any(|rule| rule == CONTEXT_ALLOW),
            "{label}: allow lacks {CONTEXT_ALLOW}"
        );
        assert!(
            !scope.ask.iter().any(|rule| rule == BROAD_ASK),
            "{label}: ask still holds {BROAD_ASK}, which outranks the allow"
        );
        for rule in scope
            .ask
            .iter()
            .filter(|rule| rule.starts_with("Bash(loom knowledge"))
        {
            let inner = rule.strip_prefix("Bash(").unwrap();
            let inner = inner.strip_suffix(')').unwrap_or(inner);
            let prefix = inner.strip_suffix('*').unwrap_or(inner);
            assert!(
                !command.starts_with(prefix),
                "{label}: ask rule {rule} matches {command:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn every_other_knowledge_subcommand_still_asks() -> Result<()> {
    let knowledge = knowledge_command();
    let names: Vec<String> = knowledge
        .get_subcommands()
        .map(|sub| sub.get_name().to_owned())
        .collect();
    for expected in ["update", "replace-section", "sync"] {
        assert!(
            names.iter().any(|name| name == expected),
            "`loom knowledge` has no {expected} subcommand: {names:?}"
        );
    }
    for sub in knowledge.get_subcommands() {
        let aliases: Vec<&str> = sub.get_all_aliases().collect();
        assert!(
            aliases.is_empty(),
            "`loom knowledge {}` has aliases {aliases:?} that bypass its ask",
            sub.get_name()
        );
    }
    let root = crate::cli::Cli::command();
    for arg in root.get_arguments() {
        assert!(
            !arg.is_global_set(),
            "the CLI root has a global argument {:?}",
            arg.get_id()
        );
    }
    for scope in every_scope()? {
        for name in names.iter().filter(|name| *name != "context") {
            let ask = format!("Bash(loom knowledge {name}*)");
            assert!(scope.ask.contains(&ask), "{}: ask lacks {ask}", scope.label);
        }
    }
    Ok(())
}

#[test]
fn a_later_knowledge_subcommand_asks_without_an_edit() {
    let synthetic = clap::Command::new("knowledge")
        .subcommand(clap::Command::new("context"))
        .subcommand(clap::Command::new("future-sub"));
    assert_eq!(
        super::permissions::knowledge_asks(&synthetic),
        vec!["Bash(loom knowledge future-sub*)".to_owned()]
    );
}
