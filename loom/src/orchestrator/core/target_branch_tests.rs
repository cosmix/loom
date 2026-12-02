use super::lifecycle_regression_tests::fixture;

#[test]
fn target_branch_is_resolved_once_per_tick() {
    let (_temp, mut orchestrator) = fixture(&[]);
    orchestrator.config.base_branch = Some("release-a".into());
    orchestrator.begin_tick_target();

    orchestrator.config.base_branch = Some("release-b".into());
    assert_eq!(orchestrator.target_branch(), "release-a");
    orchestrator.begin_tick_target();
    assert_eq!(orchestrator.target_branch(), "release-b");

    let (_temp, mut unticked) = fixture(&[]);
    unticked.config.base_branch = Some("release-c".into());
    assert_eq!(unticked.target_branch(), "release-c");
}
