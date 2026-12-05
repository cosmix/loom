use std::fs;
use std::path::Path;

use anyhow::Result;
use tempfile::TempDir;

use super::git::*;
use super::*;
use crate::test_git::TestRepo;

fn scope() -> Scope {
    Scope::Feature("alpha".to_owned())
}

fn meta(path: &str) -> VersionMeta {
    VersionMeta {
        path: path.into(),
        kind: VersionKind::ClaudeTurn {
            turn: "session/12".to_owned(),
            chat: "chat\nwith quotes \"β\"".to_owned(),
            asker: Some(PersonId("editor".to_owned())),
        },
        author: Author::Claude {
            turn: "session/12".to_owned(),
            chat: "chat\nwith quotes \"β\"".to_owned(),
            asker: Some(PersonId("editor".to_owned())),
        },
        made_at: 1700000000123,
    }
}

#[test]
fn test_hidden_chain_round_trips_metadata_and_leaves_checkout_untouched() -> Result<()> {
    let repo = TestRepo::new();
    let root = repo.path();
    repo.git(&["config", "commit.gpgsign", "true"]);
    fs::write(root.join(".gitattributes"), "*.md text eol=lf\n")?;
    fs::write(root.join("staged"), "staged contents")?;
    repo.git(&["add", "--", "staged"]);
    fs::write(root.join("staged"), "unstaged contents")?;
    let head = repo.git(&["rev-parse", "HEAD"]);
    let index = fs::read(root.join(".git/index"))?;
    let a = meta("product/alpha/a.md");
    let b = meta("product/alpha/b.md");
    let first = commit_version(root, &scope(), &a, "a\r\n")?;
    let second = commit_version(root, &scope(), &b, "b")?;

    assert_eq!(repo.git(&["rev-parse", &format!("{}^", second.0)]), first.0);
    assert_eq!(
        repo.git(&["show", "-s", "--format=%an/%cn", &second.0]),
        "loom planner/loom planner"
    );
    assert_eq!(blob_text(root, &second, &a.path)?, "a\r\n");
    assert_eq!(blob_text(root, &second, &b.path)?, "b");
    let mut walk = Vec::new();
    walk_versions(root, &scope(), |id, meta| {
        walk.push((id.clone(), meta));
        Ok(())
    })?;
    assert_eq!(walk, [(second, b), (first, a)]);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(fs::read(root.join(".git/index"))?, index);
    assert_eq!(
        fs::read_to_string(root.join("staged"))?,
        "unstaged contents"
    );
    assert!(!root.join("doc").exists());
    Ok(())
}

#[test]
fn test_stale_parent_retries_with_the_winners_tree() -> Result<()> {
    let repo = TestRepo::new();
    let root = repo.path();
    let tmp = TempDir::new()?;
    let a = meta("a.md");
    let b = meta("b.md");
    let writer = prepare(root, &scope(), &a, "a", &tmp)?;
    let winner = commit_version(root, &scope(), &b, "b")?;
    let retried = writer.publish(None)?;
    assert_eq!(
        repo.git(&["rev-parse", &format!("{}^", retried.0)]),
        winner.0
    );
    assert_eq!(blob_text(root, &retried, &a.path)?, "a");
    assert_eq!(blob_text(root, &retried, &b.path)?, "b");
    Ok(())
}

#[test]
fn test_removed_marker_preserves_the_final_event_text() -> Result<()> {
    let repo = TestRepo::new();
    let root = repo.path();
    let mut a = meta("a.md");
    let first = commit_version(root, &scope(), &a, "saved")?;
    a.kind = VersionKind::Edit {
        cause: EditCause::Removed,
    };
    let removed = commit_version(root, &scope(), &a, "unsaved final edit")?;
    assert_eq!(blob_text(root, &first, &a.path)?, "saved");
    assert!(blob_text(root, &removed, &a.path).is_err());
    assert_eq!(removed_text(root, &removed, &a.path)?, "unsaved final edit");
    delete_scope(root, &scope())?;
    walk_versions(root, &scope(), |_, _| panic!("deleted ref"))?;
    Ok(())
}

#[test]
fn test_invalid_scopes_are_rejected_without_aliasing() -> Result<()> {
    let repo = TestRepo::new();
    let root = repo.path();
    for slug in ["bad..slug", "a/b", "", "alpha.lock", "x space"] {
        assert!(ref_for(root, &Scope::Feature(slug.to_owned())).is_err());
    }
    assert_eq!(
        ref_for(root, &Scope::Plan("p".into()))?,
        "refs/loom/versions/plans/p"
    );
    Ok(())
}

#[test]
fn test_plan_ref_component_leaves_room_for_the_lock_suffix() -> Result<()> {
    let repo = TestRepo::new();
    let root = repo.path();
    let slug = "A".repeat(83);
    let name = ref_for(root, &Scope::Plan(format!("{slug}a")))?;
    assert_eq!(name.rsplit('/').next().unwrap().len(), 250);
    let error = ref_for(root, &Scope::Plan(format!("{slug}ab"))).unwrap_err();
    assert_eq!(error.to_string(), "version ref component exceeds 250 bytes");
    Ok(())
}

#[test]
fn test_oversized_branch_blob_is_refused() {
    let repo = TestRepo::new();
    let id = repo.commit_file("doc/big.md", &"x".repeat(1024 * 1024 + 1), "large");
    let err = blob_text(repo.path(), &VersionId(id), Path::new("big.md")).unwrap_err();
    assert!(err.to_string().contains("exceeds 1 MiB"));
}

#[test]
fn test_branch_ownership_requires_ancestry_and_the_exact_literal_path() -> Result<()> {
    let repo = TestRepo::builder()
        .seed("doc/a.md", "first", "root commit")
        .create();
    let root = repo.path();
    let path = Path::new("a.md");
    let first = VersionId(repo.git(&["rev-parse", "HEAD"]));
    let hidden = commit_version(root, &scope(), &meta("a.md"), "hidden")?;
    let unrelated = VersionId(repo.commit_file("doc/b.md", "other", "other path"));
    repo.git(&["checkout", "-q", "-b", "side"]);
    let side = VersionId(repo.commit_file("doc/a.md", "other branch", "side edit"));
    repo.git(&["checkout", "-q", "main"]);
    let second = VersionId(repo.commit_file("doc/a.md", "second", "second edit"));

    assert!(owns_branch_commit(root, path, &first)?);
    assert!(owns_branch_commit(root, path, &second)?);
    assert!(!owns_branch_commit(root, Path::new("*.md"), &first)?);
    for id in [unrelated, side, hidden, VersionId("HEAD".to_owned())] {
        assert!(!owns_branch_commit(root, path, &id)?);
    }
    let newest = branch_commits(root, path, 0, 1)?;
    assert_eq!(newest.len(), 1);
    assert_eq!(newest[0].0, second);
    assert_eq!(newest[0].2.message, "second edit");
    assert_eq!(branch_commits(root, path, 1, 1)?[0].0, first);
    Ok(())
}

#[test]
fn test_discovery_groups_briefs_with_their_plan_and_ignores_orphans() -> Result<()> {
    let dir = TempDir::new()?;
    let paths = [
        (
            "plans/IN_PROGRESS-PLAN-solo.md",
            Some(Scope::Plan("solo".into())),
        ),
        ("plans/briefs/solo/job.md", Some(Scope::Plan("solo".into()))),
        ("plans/alpha/archive/DONE-PLAN-p.md", Some(scope())),
        ("plans/alpha/briefs/p/job.md", Some(scope())),
        ("product/alpha/index.md", Some(scope())),
        ("plans/briefs/orphan/job.md", None),
        ("elsewhere.md", None),
    ];
    for (rel, _) in &paths {
        let path = dir.path().join("doc").join(rel);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, "# Document\n")?;
    }
    let project = crate::planning::project::Project::load(dir.path())?;
    for (rel, expected) in paths {
        assert_eq!(scope_of(&project, Path::new(rel)), expected, "{rel}");
    }
    Ok(())
}

#[test]
fn test_plan_ref_components_round_trip_without_case_or_escape_collisions() -> Result<()> {
    let repo = TestRepo::new();
    for (slug, encoded) in [
        ("my plan", "my=20plan"),
        ("v1..2", "v1=2e=2e2"),
        ("x.lock", "x=2elock"),
        ("a:b", "a=3ab"),
        ("x~1", "x=7e1"),
        ("a@{b", "a=40=7bb"),
        ("a=3ab", "a=3d3ab"),
        ("A", "=41"),
        ("a", "a"),
        ("π_2-β", "=cf=80_2-=ce=b2"),
    ] {
        let scope = Scope::Plan(slug.into());
        let name = ref_for(repo.path(), &scope)?;
        assert_eq!(name, format!("refs/loom/versions/plans/{encoded}"));
        repo.git(&["check-ref-format", &name]);
        assert_eq!(scope_from_ref(&name)?, Some(scope));
    }
    Ok(())
}

#[test]
fn test_plan_refs_escape_non_ascii_so_case_variants_never_share_a_file() -> Result<()> {
    let repo = TestRepo::new();
    let upper = ref_for(repo.path(), &Scope::Plan("Überblick".into()))?;
    let lower = ref_for(repo.path(), &Scope::Plan("überblick".into()))?;
    assert_eq!(upper, "refs/loom/versions/plans/=c3=9cberblick");
    assert_eq!(lower, "refs/loom/versions/plans/=c3=bcberblick");
    assert!(upper.is_ascii() && lower.is_ascii());
    assert_ne!(upper.to_lowercase(), lower.to_lowercase());
    // NFD spells the same word with a combining mark; it gets its own ASCII name too.
    let decomposed = ref_for(repo.path(), &Scope::Plan("u\u{308}berblick".into()))?;
    assert_eq!(decomposed, "refs/loom/versions/plans/u=cc=88berblick");
    for name in [&upper, &lower, &decomposed] {
        let scope = scope_from_ref(name)?.unwrap();
        assert_eq!(&ref_for(repo.path(), &scope)?, name);
    }
    assert!(scope_from_ref("refs/loom/versions/plans/überblick").is_err());
    Ok(())
}

#[test]
fn test_plan_ref_refuses_a_slug_whose_escapes_exceed_the_filename_limit() -> Result<()> {
    let repo = TestRepo::new();
    // 41 two-byte characters escape to 246 bytes; one more is 252, past the 250-byte limit.
    let fits = "é".repeat(41);
    let name = ref_for(repo.path(), &Scope::Plan(fits))?;
    assert_eq!(name.rsplit('/').next().map(str::len), Some(246));
    let error = ref_for(repo.path(), &Scope::Plan("é".repeat(42))).unwrap_err();
    assert_eq!(error.to_string(), "version ref component exceeds 250 bytes");
    Ok(())
}

#[test]
fn test_walk_versions_reads_chains_longer_than_one_log_batch() -> Result<()> {
    let repo = TestRepo::new();
    let root = repo.path();
    let mut made = Vec::new();
    for n in 0..260 {
        made.push(commit_version(
            root,
            &scope(),
            &meta(&format!("d{n}.md")),
            "x",
        )?);
    }
    let mut walked = Vec::new();
    walk_versions(root, &scope(), |id, meta| {
        walked.push((id.clone(), meta.path));
        Ok(())
    })?;
    made.reverse();
    let ids: Vec<_> = walked.iter().map(|(id, _)| id.clone()).collect();
    assert_eq!(ids, made);
    assert_eq!(walked[0].1, Path::new("d259.md"));
    Ok(())
}

#[test]
fn test_sha256_repository_keeps_and_walks_version_history() -> Result<()> {
    let dir = TempDir::new()?;
    let root = dir.path();
    crate::test_git::git(root, &["init", "-q", "--object-format=sha256"]);
    let first = commit_version(root, &scope(), &meta("a.md"), "one")?;
    let second = commit_version(root, &scope(), &meta("a.md"), "two")?;
    assert_eq!(second.0.len(), 64);
    assert!(is_object_id(&second.0));
    assert_eq!(blob_text(root, &first, Path::new("a.md"))?, "one");
    let mut walk = Vec::new();
    walk_versions(root, &scope(), |id, _| {
        walk.push(id.clone());
        Ok(())
    })?;
    assert_eq!(walk, [second, first]);
    assert!(!is_object_id(&"a".repeat(63)));
    assert!(!is_object_id(&"A".repeat(40)));
    Ok(())
}
