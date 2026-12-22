use super::*;

#[test]
fn attempts_start_at_zero_and_accumulate() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path();
    assert_eq!(attempt_count(work, "s1", 1), 0);
    assert_eq!(record_attempt(work, "s1", 1).unwrap(), 1);
    assert_eq!(record_attempt(work, "s1", 1).unwrap(), 2);
    assert_eq!(attempt_count(work, "s1", 1), 2);
    // Counted per dispute, not per stage.
    assert_eq!(attempt_count(work, "s1", 2), 0);
}

#[test]
fn attempt_count_survives_a_reread() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path();
    record_attempt(work, "s1", 1).unwrap();
    // A fresh read is what a restarted daemon does.
    assert_eq!(attempt_count(work, "s1", 1), 1);
}

#[test]
fn attempts_path_lives_in_the_dispute_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path();
    let dir = dispute_dir(&work.join("disputes"), "s1", 3);
    assert_eq!(attempts_file(work, "s1", 3), dir.join("attempts"));
}

#[test]
fn scratch_draft_is_named_for_the_dispute_inside_the_scratch_directory() {
    let dir = Path::new("/scratch/session-1");
    assert_eq!(scratch_verdict_draft(dir, 4), dir.join("verdict-4.json"));
}

#[test]
fn the_judge_works_in_the_disputed_worktree_when_it_exists() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path();
    let stage = Stage {
        id: "s1".to_string(),
        ..Stage::default()
    };
    assert_eq!(judge_cwd(repo, &stage), repo);

    std::fs::create_dir_all(repo.join(".worktrees").join("s1")).unwrap();
    assert_eq!(judge_cwd(repo, &stage), repo.join(".worktrees").join("s1"));

    let recorded = Stage {
        id: "s1".to_string(),
        worktree: Some("other".to_string()),
        ..Stage::default()
    };
    assert_eq!(judge_cwd(repo, &recorded), repo);
}

#[test]
fn the_judge_never_works_behind_a_link() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    let elsewhere = tmp.path().join("elsewhere");
    std::fs::create_dir(&repo).unwrap();
    std::fs::create_dir_all(elsewhere.join("s1")).unwrap();
    let worktrees = repo.join(".worktrees");
    std::os::unix::fs::symlink(&elsewhere, &worktrees).unwrap();
    let stage = Stage {
        id: "s1".to_string(),
        ..Stage::default()
    };
    assert!(worktrees.join("s1").is_dir());
    assert_eq!(judge_cwd(&repo, &stage), repo);

    std::fs::remove_file(&worktrees).unwrap();
    std::fs::create_dir(&worktrees).unwrap();
    std::os::unix::fs::symlink(elsewhere.join("s1"), worktrees.join("s1")).unwrap();
    assert_eq!(judge_cwd(&repo, &stage), repo);
}

#[test]
fn general_adjudication_uses_the_models_section() {
    use crate::fs::work_dir::config_sections::resolve_adjudication_model_effort;
    use crate::models::dispute::AdjudicationSlot;

    let tmp = tempfile::tempdir().unwrap();
    let _user = crate::user_config::redirect_user_config(tmp.path().join("user.toml"));
    let model = || resolve_adjudication_model_effort(tmp.path(), AdjudicationSlot::General).0;
    assert_eq!(model(), "opus");
    let config = tmp.path().join("config.toml");
    std::fs::write(&config, "[adjudication]\nmodel = 'haiku'").unwrap();
    assert_eq!(model(), "opus");
    std::fs::write(&config, "[models]\nadjudication_model = 'haiku'").unwrap();
    assert_eq!(model(), "haiku");
}

#[test]
fn persist_verdict_writes_a_parseable_record() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path();
    persist_verdict(
        work,
        "s1",
        1,
        &DisputeVerdict::NeedsMoreEvidence {
            questions: vec!["why?".to_string()],
        },
        "opus",
        2,
        Some("session-xyz".to_string()),
    )
    .unwrap();
    let path = verdict_file(&work.join("disputes"), "s1", 1);
    let content = std::fs::read_to_string(&path).unwrap();
    let (yaml, _) = crate::parser::frontmatter::split_frontmatter_raw(&content).unwrap();
    let record: DisputeVerdictRecord =
        crate::yaml::from_str(yaml).expect("verdict.md must parse back as a record");
    assert_eq!(record.adjudicator_attempt_count, 2);
    assert_eq!(record.model, "opus");
    assert_eq!(record.session_id.as_deref(), Some("session-xyz"));
}

#[test]
fn no_live_session_when_none_recorded() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(live_adjudication_session(tmp.path(), "s1")
        .unwrap()
        .is_none());
}

#[test]
fn malformed_inventory_defers_adjudication_session_lookup() {
    let tmp = tempfile::tempdir().unwrap();
    let sessions = tmp.path().join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    std::fs::write(sessions.join("unknown.md"), "malformed").unwrap();
    assert!(live_adjudication_session(tmp.path(), "s1").is_err());
}

#[test]
fn corrupt_attempt_counter_cannot_grant_a_session() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path();
    let path = attempts_file(work, "s1", 1);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "truncated").unwrap();
    assert!(checked_attempt_count(work, "s1", 1).is_err());
    assert!(record_attempt(work, "s1", 1).is_err());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "truncated");
}

#[test]
fn failed_attempt_charge_cannot_hand_out_a_free_slot() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path();
    let error = super::super::counter::with_write_failure(|| record_attempt(work, "s1", 1));
    assert!(error.is_err());
    assert!(!attempts_file(work, "s1", 1).exists());
    assert_eq!(record_attempt(work, "s1", 1).unwrap(), 1);
}
