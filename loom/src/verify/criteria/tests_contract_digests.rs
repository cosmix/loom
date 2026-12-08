//! [`contract_digests`] gives each criterion the digest of the contract the
//! runner would run it under. The pass cache refuses a command outside a git
//! checkout, so each test runs in one.

use std::path::Path;
use std::time::Duration;

use super::config::CriteriaConfig;
use super::confine::resolve_confinement;
use super::runner::{expanded_setup, prepare_criterion};
use super::runner_digests::contract_digests;
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, Stage};
use crate::test_git::TestRepo;
use crate::verify::context::CriteriaContext;

fn stage_with(commands: &[&str], plan_version: u32) -> Stage {
    let mut stage = Stage::new("digests".to_string(), None);
    stage.plan_version = plan_version;
    stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
    for command in commands {
        stage.add_acceptance_criterion(AcceptanceCriterion::Simple(command.to_string()));
    }
    stage
}

fn checkout() -> tempfile::TempDir {
    let dir = tempfile::TempDir::new().unwrap();
    TestRepo::builder().no_seed().init_in(dir.path());
    dir
}

fn digests(stage: &Stage, dir: &Path, config: &CriteriaConfig) -> Vec<Option<String>> {
    contract_digests(stage, Some(dir), config)
}

#[test]
fn each_digest_is_that_of_the_contract_the_runner_prepares() {
    let dir = checkout();
    let mut stage = stage_with(&["true", "test -f ${STAGE_ID}"], 2);
    stage.setup = vec!["export A=1".to_string()];
    let config = CriteriaConfig::default();
    let context = CriteriaContext::with_stage_id(dir.path(), &stage.id);
    let setup = expanded_setup(&stage, &context);
    let confinement = resolve_confinement(stage.sandbox.command_confinement, None);

    let expected: Vec<_> = stage
        .acceptance
        .iter()
        .enumerate()
        .map(|(index, criterion)| {
            let prepared = prepare_criterion(
                index,
                criterion,
                setup.as_deref(),
                &context,
                &config,
                confinement,
                true,
            );
            prepared.contract.digest()
        })
        .collect();

    assert!(expected.iter().all(Option::is_some), "{expected:?}");
    assert_eq!(digests(&stage, dir.path(), &config), expected);
}

#[test]
fn the_digest_changes_with_the_setup_the_timeout_and_the_plan_version() {
    let dir = checkout();
    let stage = stage_with(&["true"], 2);
    let config = CriteriaConfig::default();
    let base = digests(&stage, dir.path(), &config);

    let mut with_setup = stage.clone();
    with_setup.setup = vec!["export A=1".to_string()];
    let slower = CriteriaConfig {
        command_timeout: config.command_timeout + Duration::from_secs(1),
        ..config.clone()
    };

    assert_ne!(digests(&with_setup, dir.path(), &config), base);
    assert_ne!(digests(&stage, dir.path(), &slower), base);
    assert_ne!(
        digests(&stage_with(&["true"], 1), dir.path(), &config),
        base
    );
}

#[test]
fn a_criterion_the_pass_cache_refuses_has_no_digest() {
    let dir = checkout();
    let stage = stage_with(&["true", "git status", "test -n \"$HOME\"", "mktemp"], 2);

    let found = digests(&stage, dir.path(), &CriteriaConfig::default());

    assert!(found[0].is_some());
    assert_eq!(found[1..], [None, None, None]);
}
