use super::probe_config;
use super::tests::{fixture_with, Fixture};
use crate::models::stage::CommandConfinement;
use crate::verify::criteria::CachePolicy;

#[test]
#[serial_test::serial]
fn contract_cache_policy_defaults_to_environment_and_trials_bypass() {
    let mut fixture = fixture_with(Vec::new());
    fixture.stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
    let Fixture {
        stage,
        work_dir,
        worktree,
        ..
    } = &fixture;
    let config = |cache, trial| probe_config(stage, work_dir, worktree, cache, trial).unwrap();

    assert_eq!(
        config(Some(CachePolicy::Refresh), false).cache,
        CachePolicy::Refresh
    );
    assert_eq!(
        config(Some(CachePolicy::Refresh), true).cache,
        CachePolicy::Bypass
    );
    assert_eq!(config(None, false).cache, CachePolicy::from_env());
}
