use super::*;
use std::fs;
use std::os::unix::fs::symlink;
use tempfile::{tempdir, TempDir};

fn fixture() -> Result<(TempDir, SessionDir)> {
    let root = tempdir()?;
    let session = root.path().join("session");
    fs::create_dir(&session)?;
    Ok((root, SessionDir::new(session)))
}

fn put(root: &Path, relative: &str) -> Result<()> {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, "existing")?;
    Ok(())
}

fn start(root: &Path, dir: &SessionDir, size: KickoffSize) -> Result<()> {
    write(dir, &SessionScope::kickoff(root, size)?)
}

fn assert_denied(scope: &SessionScope, path: &str, expected: &str) {
    let reason = scope
        .allows_write(Path::new(path), &DocsRoot::default())
        .unwrap_err();
    assert!(reason.contains(expected), "{reason}");
}

#[test]
fn open_allows_everything_without_peer_tools() {
    for path in [
        "doc/product/new/index.md",
        "doc/loom/config.md",
        "src/main.rs",
        "/tmp/x",
    ] {
        assert_eq!(
            SessionScope::Open.allows_write(Path::new(path), &DocsRoot::default()),
            Ok(())
        );
    }
    assert!(!SessionScope::Open.peer_tools());
}

#[test]
fn kickoff_denies_documents_until_confirmation() -> Result<()> {
    let root = tempdir()?;
    let scope = SessionScope::kickoff(root.path(), KickoffSize::Feature)?;
    for path in [
        "doc/product/new/index.md",
        "doc/plans/PLAN-new.md",
        "doc/other.md",
        "doc/plans/briefs/new/brief.md",
    ] {
        assert_denied(&scope, path, "until the size and name are confirmed");
    }
    assert!(!scope.peer_tools());
    Ok(())
}

#[test]
fn feature_grant_allows_only_its_index() -> Result<()> {
    let (root, dir) = fixture()?;
    start(root.path(), &dir, KickoffSize::Feature)?;
    let armed = arm_kickoff(&dir, root.path(), KickoffSize::Feature, "new-feature")?;
    assert_eq!(
        armed.document,
        Path::new("doc/product/new-feature/index.md")
    );
    assert_eq!(armed.bundle, None);
    let scope = load(&dir, &DocsRoot::default())?;
    assert_eq!(
        scope.allows_write(&armed.document, &DocsRoot::default()),
        Ok(())
    );
    for path in [
        "doc/product/new-feature/section_1.md",
        "doc/product/other/index.md",
        "doc/product/new-feature",
        "doc/plans/PLAN-new-feature.md",
    ] {
        assert_denied(&scope, path, "only doc/product/new-feature/index.md");
    }
    Ok(())
}

#[test]
fn plan_grant_allows_its_document_and_strict_bundle_descendants() -> Result<()> {
    let (root, dir) = fixture()?;
    start(root.path(), &dir, KickoffSize::Plan)?;
    let armed = arm_kickoff(&dir, root.path(), KickoffSize::Plan, "new-plan")?;
    assert_eq!(armed.document, Path::new("doc/plans/PLAN-new-plan.md"));
    assert_eq!(armed.bundle, Some("doc/plans/briefs/new-plan".into()));
    let scope = load(&dir, &DocsRoot::default())?;
    for path in [
        "doc/plans/PLAN-new-plan.md",
        "doc/plans/briefs/new-plan/brief.md",
        "doc/plans/briefs/new-plan/nested/unit.md",
    ] {
        assert_eq!(
            scope.allows_write(Path::new(path), &DocsRoot::default()),
            Ok(())
        );
    }
    for path in [
        "doc/plans/briefs/new-plan",
        "doc/plans/briefs/new-plan-sibling/x.md",
        "doc/plans/PLAN-other.md",
        "doc/product/new-plan/index.md",
    ] {
        assert_denied(&scope, path, "only doc/plans/PLAN-new-plan.md");
    }
    Ok(())
}

#[test]
fn arm_refuses_invalid_names() -> Result<()> {
    let (root, dir) = fixture()?;
    for name in ["Uppercase", "with/slash", "..", "", "archive", "briefs"] {
        for size in [KickoffSize::Feature, KickoffSize::Plan] {
            start(root.path(), &dir, size)?;
            let result = arm_kickoff(&dir, root.path(), size, name);
            assert_eq!(result, Err(ArmRefusal::InvalidName(name.into())));
        }
    }
    Ok(())
}

fn assert_clash(size: KickoffSize, name: &str, file: &str, clash: &str) -> Result<()> {
    for present_at_start in [true, false] {
        let (root, dir) = fixture()?;
        if present_at_start {
            put(root.path(), file)?;
        }
        start(root.path(), &dir, size)?;
        if present_at_start {
            fs::remove_dir_all(root.path().join("doc"))?;
        } else {
            put(root.path(), file)?;
        }
        let result = arm_kickoff(&dir, root.path(), size, name);
        assert_eq!(result, Err(ArmRefusal::Exists(clash.into())));
    }
    Ok(())
}

#[test]
fn arm_refuses_feature_names_case_insensitively_from_snapshot_and_live_listing() -> Result<()> {
    for name in ["foo", "Foo"] {
        let directory = format!("doc/product/{name}");
        let file = format!("{directory}/index.md");
        assert_clash(KickoffSize::Feature, "foo", &file, &directory)?;
    }
    Ok(())
}

#[test]
fn arm_refuses_features_known_only_through_their_plan_directory() -> Result<()> {
    for name in ["foo", "Foo"] {
        let directory = format!("doc/plans/{name}");
        let file = format!("{directory}/index.md");
        assert_clash(KickoffSize::Feature, "foo", &file, &directory)?;
    }
    Ok(())
}

#[test]
fn arm_refuses_plan_slug_clashes_in_every_home_and_archive() -> Result<()> {
    for path in [
        "doc/plans/PLAN-Foo.md",
        "doc/plans/feature/IN_PROGRESS-PLAN-Foo.md",
        "doc/plans/archive/DONE-PLAN-Foo.md",
        "doc/plans/feature/archive/RETIRED-PLAN-Foo.md",
    ] {
        assert_clash(KickoffSize::Plan, "foo", path, path)?;
    }
    Ok(())
}

#[test]
fn arm_refuses_an_existing_bundle_case_insensitively() -> Result<()> {
    let bundle = "doc/plans/briefs/Foo";
    assert_clash(
        KickoffSize::Plan,
        "foo",
        &format!("{bundle}/index.md"),
        bundle,
    )
}

#[test]
fn a_bundle_named_like_a_plan_is_not_a_plan_slug_clash() -> Result<()> {
    let (root, dir) = fixture()?;
    fs::create_dir_all(root.path().join("doc/plans/feature/briefs/PLAN-new.md"))?;
    start(root.path(), &dir, KickoffSize::Plan)?;
    assert!(arm_kickoff(&dir, root.path(), KickoffSize::Plan, "new").is_ok());
    Ok(())
}

#[test]
fn snapshot_includes_bundles_below_nested_briefs_directories() -> Result<()> {
    let root = tempdir()?;
    fs::create_dir_all(root.path().join("doc/plans/feature/archive/briefs/nested"))?;
    let SessionScope::Kickoff(scope) = SessionScope::kickoff(root.path(), KickoffSize::Feature)?
    else {
        unreachable!()
    };
    assert_eq!(
        scope.existing,
        vec![
            PathBuf::from("doc/plans/feature"),
            "doc/plans/feature/archive/briefs/nested".into(),
        ]
    );
    Ok(())
}

#[test]
fn arm_refuses_a_second_grant() -> Result<()> {
    let (root, dir) = fixture()?;
    start(root.path(), &dir, KickoffSize::Feature)?;
    arm_kickoff(&dir, root.path(), KickoffSize::Feature, "first")?;
    let result = arm_kickoff(&dir, root.path(), KickoffSize::Plan, "second");
    assert_eq!(result, Err(ArmRefusal::AlreadyConfirmed));
    Ok(())
}

#[test]
fn arm_refuses_non_kickoff_scopes() -> Result<()> {
    let (root, dir) = fixture()?;
    for scope in [
        SessionScope::Open,
        SessionScope::team(vec!["doc/a.md".into()], vec![], &DocsRoot::default())?,
    ] {
        write(&dir, &scope)?;
        let result = arm_kickoff(&dir, root.path(), KickoffSize::Feature, "new");
        assert_eq!(result, Err(ArmRefusal::NotKickoff));
    }
    Ok(())
}

#[test]
fn snapshot_records_links_without_listing_their_targets() -> Result<()> {
    let (root, dir) = fixture()?;
    let outside = tempdir()?;
    put(outside.path(), "PLAN-hidden.md")?;
    fs::create_dir_all(root.path().join("doc/product"))?;
    fs::create_dir_all(root.path().join("doc/plans/feature/briefs"))?;
    symlink(outside.path(), root.path().join("doc/product/linked"))?;
    symlink(outside.path(), root.path().join("doc/plans/linked-home"))?;
    symlink("missing", root.path().join("doc/plans/PLAN-linked.md"))?;
    symlink(
        outside.path(),
        root.path().join("doc/plans/feature/briefs/linked"),
    )?;
    let scope = SessionScope::kickoff(root.path(), KickoffSize::Feature)?;
    let SessionScope::Kickoff(kickoff) = &scope else {
        unreachable!()
    };
    assert_eq!(
        kickoff.existing,
        vec![
            PathBuf::from("doc/plans/PLAN-linked.md"),
            "doc/plans/feature".into(),
            "doc/plans/feature/briefs/linked".into(),
            "doc/plans/linked-home".into(),
            "doc/product/linked".into()
        ]
    );
    write(&dir, &scope)?;
    let result = arm_kickoff(&dir, root.path(), KickoffSize::Feature, "linked");
    assert_eq!(result, Err(ArmRefusal::Exists("doc/product/linked".into())));
    start(root.path(), &dir, KickoffSize::Plan)?;
    let result = arm_kickoff(&dir, root.path(), KickoffSize::Plan, "linked");
    assert_eq!(
        result,
        Err(ArmRefusal::Exists("doc/plans/PLAN-linked.md".into()))
    );
    Ok(())
}

#[test]
fn arm_refuses_a_size_other_than_the_one_started() -> Result<()> {
    for (started, other) in [
        (KickoffSize::Feature, KickoffSize::Plan),
        (KickoffSize::Plan, KickoffSize::Feature),
    ] {
        let (root, dir) = fixture()?;
        start(root.path(), &dir, started)?;
        let result = arm_kickoff(&dir, root.path(), other, "new");
        assert_eq!(result, Err(ArmRefusal::WrongSize(started)));
        assert_eq!(
            load(&dir, &DocsRoot::default())?,
            SessionScope::kickoff(root.path(), started)?
        );
    }
    assert_eq!(
        ArmRefusal::WrongSize(KickoffSize::Feature).to_string(),
        "This kickoff was started as a feature."
    );
    assert_eq!(
        ArmRefusal::WrongSize(KickoffSize::Plan).to_string(),
        "This kickoff was started as a standalone plan."
    );
    Ok(())
}

#[test]
fn a_resumed_kickoff_may_write_its_existing_target_and_nothing_else() -> Result<()> {
    let (root, dir) = fixture()?;
    put(root.path(), "doc/plans/PLAN-half.md")?;
    put(root.path(), "doc/plans/briefs/half/unit.md")?;
    let scope = SessionScope::kickoff_resumed(KickoffSize::Plan, "half")?;
    for path in ["doc/plans/PLAN-half.md", "doc/plans/briefs/half/unit.md"] {
        assert_eq!(
            scope.allows_write(Path::new(path), &DocsRoot::default()),
            Ok(())
        );
    }
    for path in ["doc/plans/PLAN-other.md", "doc/product/half/index.md"] {
        assert_denied(&scope, path, "only doc/plans/PLAN-half.md");
    }
    write(&dir, &scope)?;
    let result = arm_kickoff(&dir, root.path(), KickoffSize::Plan, "other");
    assert_eq!(result, Err(ArmRefusal::AlreadyConfirmed));
    assert_eq!(load(&dir, &DocsRoot::default())?, scope);
    Ok(())
}

#[test]
fn a_resumed_kickoff_refuses_an_invalid_name() -> Result<()> {
    for name in ["Uppercase", "with/slash", "..", "", "archive"] {
        let result = SessionScope::kickoff_resumed(KickoffSize::Feature, name);
        assert!(result.is_err(), "{name:?}");
    }
    Ok(())
}

#[test]
fn a_docs_root_moves_the_kickoff_target_and_the_team_paths() -> Result<()> {
    let (root, dir) = fixture()?;
    fs::create_dir(root.path().join("docs"))?;
    start(root.path(), &dir, KickoffSize::Plan)?;
    let armed = arm_kickoff(&dir, root.path(), KickoffSize::Plan, "new-plan")?;
    assert_eq!(armed.document, Path::new("docs/plans/PLAN-new-plan.md"));
    assert_eq!(armed.bundle, Some("docs/plans/briefs/new-plan".into()));
    let docs = DocsRoot::parse("docs")?;
    let scope = load(&dir, &docs)?;
    assert_eq!(scope.allows_write(&armed.document, &docs), Ok(()));
    assert_denied_in(&scope, "doc/plans/PLAN-new-plan.md", &docs);

    let team = |path: &str| SessionScope::team(vec![path.into()], Vec::new(), &docs);
    assert!(team("docs/product/x/index.md").is_ok());
    assert!(team("doc/x.md").is_err());
    assert!(team("docs/loom/knowledge/x.md").is_err());
    assert!(team("docs").is_err());
    Ok(())
}

fn assert_denied_in(scope: &SessionScope, path: &str, docs: &DocsRoot) {
    assert!(scope.allows_write(Path::new(path), docs).is_err(), "{path}");
}

#[path = "scope_tests_io.rs"]
mod io;
