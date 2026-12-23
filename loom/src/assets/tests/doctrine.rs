//! The managed doctrine documents: when they are rewritten in place, when the
//! operator's own copy is preserved beside them, and which destinations the
//! installer refuses to write at all.

use std::fs;
use std::os::unix::fs::symlink;

use super::{backup_count, first_distinctive_line, paths};
use crate::assets::install::test_env::InstallRootsEnv;
use crate::assets::install::{install_all, install_doctrine, InstallPaths};
use serial_test::serial;
use tempfile::TempDir;

fn doctrine_paths(temp: &TempDir) -> InstallPaths {
    let paths = paths(temp);
    fs::create_dir_all(&paths.claude_dir).unwrap();
    fs::create_dir_all(&paths.codex_dir).unwrap();
    fs::create_dir_all(&paths.gemini_dir).unwrap();
    paths
}

#[test]
fn changed_managed_body_keeps_only_one_backup() {
    let temp = TempDir::new().unwrap();
    let paths = doctrine_paths(&temp);
    install_doctrine(&paths).unwrap();
    fs::write(paths.claude_dir.join("CLAUDE.md"), "first change").unwrap();

    assert_eq!(install_doctrine(&paths).unwrap().len(), 1);
    assert_eq!(backup_count(&paths.claude_dir, "CLAUDE.md"), 1);
    fs::write(paths.claude_dir.join("CLAUDE.md"), "second change").unwrap();

    assert_eq!(install_doctrine(&paths).unwrap().len(), 1);
    assert_eq!(backup_count(&paths.claude_dir, "CLAUDE.md"), 1);
}

#[test]
fn stale_managed_body_is_rewritten_without_backup() {
    let temp = TempDir::new().unwrap();
    let paths = doctrine_paths(&temp);
    install_doctrine(&paths).unwrap();
    let dest = paths.claude_dir.join("CLAUDE.md");
    fs::write(
        &dest,
        "# ───\n# claude-loom | updated 2020-01-01 00:00:00\n# ───\n\nan older template\n",
    )
    .unwrap();

    let backups = install_doctrine(&paths).unwrap();

    assert!(backups.is_empty());
    assert_eq!(backup_count(&paths.claude_dir, "CLAUDE.md"), 0);
    let content = fs::read_to_string(&dest).unwrap();
    assert!(content.contains(first_distinctive_line(crate::assets::CLAUDE_MD_TEMPLATE)));
}

/// `install.sh` stamps `installed` where the installer stamps `updated`, and
/// both mark loom's own output: neither is ever backed up.
#[test]
fn install_sh_header_is_recognised_as_managed() {
    let temp = TempDir::new().unwrap();
    let paths = doctrine_paths(&temp);
    let dest = paths.claude_dir.join("CLAUDE.md");
    let rule = "───────────────────────────────────────────────────────────";
    fs::write(
        &dest,
        format!("# {rule}\n# claude-loom | installed 2026-01-01 00:00:00\n# {rule}\n\nstale\n"),
    )
    .unwrap();

    let backups = install_doctrine(&paths).unwrap();

    assert!(backups.is_empty());
    assert_eq!(backup_count(&paths.claude_dir, "CLAUDE.md"), 0);
    let content = fs::read_to_string(&dest).unwrap();
    assert!(content.contains(first_distinctive_line(crate::assets::CLAUDE_MD_TEMPLATE)));
}

#[test]
fn symlinked_doctrine_file_is_written_through() {
    let temp = TempDir::new().unwrap();
    let paths = doctrine_paths(&temp);
    let target = temp.path().join("dotfiles/CLAUDE.md");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "operator content").unwrap();
    let link = paths.claude_dir.join("CLAUDE.md");
    std::os::unix::fs::symlink(&target, &link).unwrap();

    let backups = install_doctrine(&paths).unwrap();

    assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
    assert!(fs::read_to_string(&target)
        .unwrap()
        .contains(first_distinctive_line(crate::assets::CLAUDE_MD_TEMPLATE)));
    assert_eq!(backup_count(&paths.claude_dir, "CLAUDE.md"), 1);
    assert_eq!(backups.len(), 1);
    assert_eq!(fs::read_to_string(&backups[0]).unwrap(), "operator content");
}

/// Writing through a dangling link would create the file at the link's target,
/// outside the tree loom was asked to install into.
#[test]
fn dangling_symlinked_doctrine_file_is_rejected() {
    let temp = TempDir::new().unwrap();
    let paths = doctrine_paths(&temp);
    let target = temp.path().join("dotfiles/CLAUDE.md");
    let link = paths.claude_dir.join("CLAUDE.md");
    std::os::unix::fs::symlink(&target, &link).unwrap();

    let error = install_doctrine(&paths).unwrap_err();

    let message = format!("{error:#}");
    assert!(message.contains(&link.display().to_string()), "{message}");
    assert!(message.contains(&target.display().to_string()), "{message}");
    assert!(!target.exists());
    assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
}

/// Run a full install under an overridden `HOME`, after `arrange` has laid out
/// the three client roots, and return the refusal it must produce.
fn refused_install(temp: &TempDir, arrange: impl FnOnce(&InstallPaths)) -> (InstallPaths, String) {
    let _env = InstallRootsEnv::isolate(temp.path());
    let paths = doctrine_paths(temp);
    arrange(&paths);
    let error = format!("{:#}", install_all(&paths, None, false).unwrap_err());
    (paths, error)
}

fn assert_nothing_placed(paths: &InstallPaths) {
    assert!(!paths.claude_dir.join("agents").exists());
    assert!(!paths.codex_dir.join("loom-skill-catalog").exists());
    assert!(!paths.gemini_dir.join("loom-skill-catalog").exists());
}

#[test]
#[serial]
fn destinations_sharing_a_file_with_different_content_are_refused() {
    for (link_root, link_name) in [("gemini", "GEMINI.md"), ("codex", "AGENTS.md")] {
        let temp = TempDir::new().unwrap();
        let (paths, error) = refused_install(&temp, |paths| {
            let shared = paths.claude_dir.join("CLAUDE.md");
            fs::write(&shared, "operator rules").unwrap();
            symlink(&shared, temp.path().join(link_root).join(link_name)).unwrap();
        });

        assert!(error.contains("same file"), "{error}");
        assert_nothing_placed(&paths);
        let kept = fs::read_to_string(paths.claude_dir.join("CLAUDE.md")).unwrap();
        assert_eq!(kept, "operator rules");
    }
}

#[test]
#[serial]
fn destinations_sharing_a_file_with_identical_content_are_installed() {
    let temp = TempDir::new().unwrap();
    let paths = doctrine_paths(&temp);
    let shared = paths.codex_dir.join("AGENTS.md");
    fs::write(&shared, "operator rules").unwrap();
    symlink(&shared, paths.gemini_dir.join("GEMINI.md")).unwrap();

    install_doctrine(&paths).unwrap();

    let written = fs::read_to_string(&shared).unwrap();
    assert!(written.contains(first_distinctive_line(crate::assets::AGENTS_MD_TEMPLATE)));
}

#[test]
#[serial]
fn a_dangling_doctrine_symlink_is_refused_before_anything_is_placed() {
    let temp = TempDir::new().unwrap();
    let (paths, error) = refused_install(&temp, |paths| {
        symlink(temp.path().join("gone"), paths.gemini_dir.join("GEMINI.md")).unwrap();
    });

    assert!(error.contains("does not exist"), "{error}");
    assert_nothing_placed(&paths);
}

#[test]
#[serial]
fn claude_and_codex_sharing_a_skills_directory_is_refused() {
    let temp = TempDir::new().unwrap();
    let (paths, error) = refused_install(&temp, |paths| {
        fs::create_dir_all(paths.claude_dir.join("skills")).unwrap();
        symlink(
            paths.claude_dir.join("skills"),
            paths.codex_dir.join("skills"),
        )
        .unwrap();
    });

    assert!(error.contains("same directory"), "{error}");
    assert_nothing_placed(&paths);
}
