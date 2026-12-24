//! Unit tests for `host_dirs.rs`.

use super::*;
use std::os::unix::fs::{symlink, PermissionsExt};
use tempfile::TempDir;

/// A home directory holding the directories `apps`.
fn home_with(apps: &[&str]) -> TempDir {
    let home = TempDir::new().unwrap();
    for app in apps {
        std::fs::create_dir_all(home.path().join(app)).unwrap();
    }
    home
}

fn ensure(home: &Path) {
    ControlSurfaces::new(Path::new("/repo/.loom/work"), None, &[], Some(home))
        .ensure_home_dirs(false);
}

const APPS: [&str; 3] = [".claude", ".codex", ".gemini/antigravity-cli"];

#[test]
fn every_denied_directory_of_a_used_application_is_created_or_replaces_a_placeholder() {
    for placeholder in [false, true] {
        let home = home_with(&APPS);
        std::fs::write(home.path().join(INSTALL_RECORD), "skills = \"all\"\n").unwrap();
        let dirs = HOME_SURFACES
            .iter()
            .filter_map(|surface| surface.strip_suffix("/**"))
            .map(|dir| home.path().join(dir));
        let dirs: Vec<_> = dirs.collect();
        if placeholder {
            for dir in &dirs {
                std::fs::write(dir, "").unwrap();
            }
        }

        ensure(home.path());

        for dir in &dirs {
            let meta = dir.symlink_metadata().unwrap();
            assert!(meta.is_dir(), "{} ({placeholder})", dir.display());
            assert_eq!(meta.permissions().mode() & 0o777, 0o700);
        }
    }
}

#[test]
fn an_unused_application_and_a_denied_file_get_nothing() {
    let home = home_with(&[".claude", ".gemini"]);

    ensure(home.path());

    assert!(!home.path().join(".codex").exists());
    let gemini = std::fs::read_dir(home.path().join(".gemini")).unwrap();
    assert_eq!(gemini.count(), 0, "the Gemini CLI alone is not agy");
    let files = HOME_SURFACES.iter().filter(|s| !s.ends_with("/**"));
    for file in files {
        assert!(!home.path().join(file).exists(), "{file}");
    }
}

#[test]
fn an_installed_agy_gets_its_directories_before_it_first_runs() {
    let home = home_with(&[".gemini"]);

    ControlSurfaces::new(Path::new("/repo/.loom/work"), None, &[], Some(home.path()))
        .ensure_home_dirs(true);

    assert!(home.path().join(".gemini/config").is_dir());
    assert!(!home.path().join(AGY_OWN).exists());
}

#[test]
fn an_unrecorded_skill_layout_is_not_changed_by_an_empty_catalog() {
    let home = home_with(&APPS);
    let claude = home.path().join(".claude");
    let before = crate::skills::SkillLayout::read(&claude);

    ensure(home.path());

    assert_eq!(crate::skills::SkillLayout::read(&claude), before);
    assert!(!home.path().join(CLAUDE_CATALOG).exists());
}

#[test]
fn a_link_and_a_file_with_content_are_kept() {
    let home = home_with(&APPS);
    let target = TempDir::new().unwrap();
    let (agents, prompts) = (
        home.path().join(".claude/agents"),
        home.path().join(".codex/prompts"),
    );
    symlink(target.path(), &agents).unwrap();
    std::fs::write(&prompts, "text").unwrap();

    ensure(home.path());

    assert_eq!(std::fs::read_link(&agents).unwrap(), target.path());
    assert_eq!(std::fs::read_to_string(&prompts).unwrap(), "text");
}

const KNOWLEDGE: &str = "doc/loom/knowledge";

fn ensure_knowledge(cwd: &Path, entry: &str) {
    ensure_denied_knowledge_dir(
        cwd,
        &DocsRoot::default(),
        &["src/generated".to_owned(), entry.to_owned()],
    );
}

#[test]
fn a_denied_knowledge_directory_is_created_and_no_other_entry_is() {
    for present in ["", "doc", "doc/loom"] {
        let cwd = TempDir::new().unwrap();
        std::fs::create_dir_all(cwd.path().join(present)).unwrap();

        ensure_knowledge(cwd.path(), KNOWLEDGE);

        assert!(cwd.path().join(KNOWLEDGE).is_dir(), "{present:?}");
        assert!(!cwd.path().join("src").exists());
    }
    let cwd = TempDir::new().unwrap();
    std::fs::create_dir_all(cwd.path().join("doc/loom")).unwrap();
    std::fs::write(cwd.path().join(KNOWLEDGE), "").unwrap();
    ensure_knowledge(cwd.path(), KNOWLEDGE);
    assert!(cwd.path().join(KNOWLEDGE).is_dir(), "a placeholder");
}

/// Another root's tree would be a second docs root, and a knowledge file is no
/// directory.
#[test]
fn only_the_resolved_roots_knowledge_directory_is_created() {
    let cwd = TempDir::new().unwrap();
    for entry in ["docs/loom/knowledge", "doc/loom/knowledge/INDEX.md"] {
        ensure_knowledge(cwd.path(), entry);
    }
    assert_eq!(std::fs::read_dir(cwd.path()).unwrap().count(), 0);
}

#[test]
fn the_knowledge_directory_is_not_created_through_a_link_or_a_glob() {
    let cwd = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();
    symlink(target.path(), cwd.path().join("doc")).unwrap();

    ensure_knowledge(cwd.path(), KNOWLEDGE);
    ensure_knowledge(cwd.path(), "docs/loom/knowledge/**");

    assert_eq!(std::fs::read_dir(target.path()).unwrap().count(), 0);
    assert!(!cwd.path().join("docs").exists());
}
