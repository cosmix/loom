//! The agy install target (`~/.gemini`), the skills Codex and agy get in place
//! of the slash commands, and the agreement of the three catalog loaders.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use tempfile::TempDir;

use super::{asset_content, backup_count, first_distinctive_line, install, paths};
use crate::assets::install::{install_all, install_doctrine, InstallPaths};
use crate::assets::{
    Asset, AGENTS_MD_TEMPLATE, AGY_SKILLS, CLAUDE_COMMANDS, CODEX_SKILLS, COMMAND_SKILLS, SKILLS,
};
use crate::skills::{is_core_skill, SkillLayout};

const LOADER: &str = "loom-skills/SKILL.md";

/// The names of the directories in `dir`.
fn dir_names(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

fn names(assets: &[Asset]) -> BTreeSet<String> {
    assets
        .iter()
        .map(|(key, _)| key.split_once('/').unwrap().0.to_string())
        .collect()
}

#[test]
fn core_keeps_domain_skills_out_of_the_directory_agy_scans() {
    let temp = TempDir::new().unwrap();
    let report = install(&temp, SkillLayout::Core);
    let paths = paths(&temp);

    let (core, domain): (BTreeSet<_>, BTreeSet<_>) = names(SKILLS)
        .into_iter()
        .partition(|name| is_core_skill(name));
    let own = &names(AGY_SKILLS) | &names(COMMAND_SKILLS);
    let resident = dir_names(&paths.agy_skills_dir());
    let catalogued = dir_names(&paths.gemini_dir.join("loom-skill-catalog"));
    assert_eq!(resident, &core | &own);
    assert_eq!(catalogued, domain);
    assert_eq!(report.agy_skills.resident, resident.len());
    assert_eq!(report.agy_skills.catalogued, catalogued.len());
}

#[test]
fn all_puts_every_skill_in_the_directory_agy_scans() {
    let temp = TempDir::new().unwrap();
    install(&temp, SkillLayout::Core);
    install(&temp, SkillLayout::All);
    let paths = paths(&temp);

    let resident = dir_names(&paths.agy_skills_dir());
    assert!(names(SKILLS).is_subset(&resident), "{resident:?}");
    assert!(!paths.gemini_dir.join("loom-skill-catalog").exists());

    install(&temp, SkillLayout::Core);
    assert!(!paths.agy_skills_dir().join("loom-rust").exists());
}

#[test]
fn agy_gets_its_own_loader_and_no_bare_named_skill() {
    let temp = TempDir::new().unwrap();
    install(&temp, SkillLayout::Core);
    let skills = paths(&temp).agy_skills_dir();

    let loader = fs::read_to_string(skills.join(LOADER)).unwrap();
    assert_eq!(loader, asset_content(AGY_SKILLS, LOADER));
    assert!(loader.contains("~/.gemini/loom-skill-catalog/<argument>/SKILL.md"));
    assert!(!loader.contains(".codex") && !loader.contains(".claude"));
    for name in dir_names(&skills) {
        assert!(name.starts_with("loom-"), "{name} is an operator's name");
    }
}

/// Codex and agy have no loom slash commands, so each one ships to both as a
/// skill with a short resident description. Codex's pressure skill keeps the
/// bare name `loom pressure` invokes.
#[test]
fn every_slash_command_reaches_codex_and_agy_as_a_skill() {
    let temp = TempDir::new().unwrap();
    install(&temp, SkillLayout::Core);
    let paths = paths(&temp);

    for (file, _) in CLAUDE_COMMANDS {
        let command = file.strip_suffix(".md").unwrap();
        let prefixed = format!("loom-{command}");
        let codex_name = if command == "pressure" {
            command
        } else {
            &prefixed
        };
        for (root, name) in [
            (paths.codex_dir.join("skills"), codex_name),
            (paths.agy_skills_dir(), prefixed.as_str()),
        ] {
            let path = root.join(name).join("SKILL.md");
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            let mut lines = text.lines().skip(1);
            assert_eq!(lines.next().unwrap(), format!("name: {name}"));
            let description = lines.next().unwrap();
            assert!(description.starts_with("description: ") && description.len() <= 170);
            assert!(
                !text.contains("$1"),
                "{} has a slash-command argument",
                path.display()
            );
        }
        assert!(!paths.claude_dir.join("skills").join(&prefixed).exists());
    }
}

/// A row missing from one loader hides that skill from one client.
#[test]
fn every_loader_table_lists_exactly_the_catalogued_skills() {
    let rows = |assets| -> Vec<&'static str> {
        asset_content(assets, LOADER)
            .lines()
            .filter(|line| line.starts_with("| `loom-"))
            .collect()
    };
    let claude = rows(SKILLS);
    let listed: BTreeSet<String> = claude
        .iter()
        .map(|row| row.split('`').nth(1).unwrap().to_string())
        .collect();
    let mut catalogued = names(SKILLS);
    catalogued.retain(|name| !is_core_skill(name));

    assert_eq!(listed, catalogued);
    assert_eq!(claude.len(), listed.len());
    assert_eq!(rows(CODEX_SKILLS), claude);
    assert_eq!(rows(AGY_SKILLS), claude);
}

#[test]
fn operator_skills_and_agy_state_survive_both_layouts() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);
    let owned = [
        "config/skills/distill/SKILL.md",
        "config/skills/pressure/SKILL.md",
        "config/skills/loom-mine/SKILL.md",
        "loom-skill-catalog/loom-mine/SKILL.md",
        "skills/gemini-cli-skill/SKILL.md",
        "config/config.json",
    ]
    .map(|path| paths.gemini_dir.join(path));
    for path in &owned {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "user-owned").unwrap();
    }

    for layout in [SkillLayout::Core, SkillLayout::All] {
        install(&temp, layout);
        for path in &owned {
            let content = fs::read_to_string(path).unwrap();
            assert_eq!(content, "user-owned", "{}", path.display());
        }
    }
}

#[test]
fn an_operator_gemini_md_is_backed_up_once_then_managed() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);
    fs::create_dir_all(&paths.gemini_dir).unwrap();
    let dest = paths.gemini_dir.join("GEMINI.md");
    fs::write(&dest, "operator rules").unwrap();

    let backups = install_doctrine(&paths).unwrap();

    assert_eq!(backups.len(), 1);
    assert_eq!(fs::read_to_string(&backups[0]).unwrap(), "operator rules");
    let content = fs::read_to_string(&dest).unwrap();
    assert!(content.starts_with("# ─"));
    assert!(content.contains(first_distinctive_line(AGENTS_MD_TEMPLATE)));
    assert!(install_doctrine(&paths).unwrap().is_empty());
    assert_eq!(backup_count(&paths.gemini_dir, "GEMINI.md"), 1);
}

#[test]
fn a_dangling_gemini_md_link_is_refused() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);
    fs::create_dir_all(&paths.gemini_dir).unwrap();
    let target = temp.path().join("dotfiles/GEMINI.md");
    symlink(&target, paths.gemini_dir.join("GEMINI.md")).unwrap();

    let error = format!("{:#}", install_doctrine(&paths).unwrap_err());

    assert!(error.contains(&target.display().to_string()), "{error}");
    assert!(!target.exists());
}

/// Sharing a skills directory would replace the other client's loader.
#[test]
fn an_agy_skills_link_into_another_client_is_refused() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);
    let claude_skills = paths.claude_dir.join("skills");
    fs::create_dir_all(&claude_skills).unwrap();
    fs::create_dir_all(paths.gemini_dir.join("config")).unwrap();
    symlink(&claude_skills, paths.agy_skills_dir()).unwrap();

    let error = install_all(&paths, Some(SkillLayout::Core), false).unwrap_err();

    assert!(format!("{error:#}").contains("same directory"), "{error:#}");
    assert!(dir_names(&claude_skills).is_empty());
}

fn assert_refused(paths: &InstallPaths, needle: &str) {
    let error = install_all(paths, Some(SkillLayout::Core), false).unwrap_err();
    assert!(format!("{error:#}").contains(needle), "{error:#}");
}

#[test]
fn an_agy_root_equal_to_another_client_root_is_refused() {
    let temp = TempDir::new().unwrap();
    for client in ["claude", "codex"] {
        let mut paths = paths(&temp);
        paths.gemini_dir = match client {
            "claude" => paths.claude_dir.clone(),
            _ => paths.codex_dir.clone(),
        };

        assert_refused(&paths, "same directory");
        assert!(!paths.gemini_dir.join("GEMINI.md").exists(), "{client}");
    }
}

#[test]
fn linked_codex_and_agy_skills_directories_are_refused() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);
    let codex_skills = paths.codex_dir.join("skills");
    fs::create_dir_all(&codex_skills).unwrap();
    fs::create_dir_all(paths.gemini_dir.join("config")).unwrap();
    symlink(&codex_skills, paths.agy_skills_dir()).unwrap();

    assert_refused(&paths, "same directory");
    assert!(dir_names(&codex_skills).is_empty());
}

/// The target may be a skills directory the install has not created yet.
#[test]
fn a_dangling_skills_directory_link_is_refused_for_every_client() {
    for client in 0..3 {
        let temp = TempDir::new().unwrap();
        let paths = paths(&temp);
        let skills = [
            paths.claude_dir.join("skills"),
            paths.codex_dir.join("skills"),
            paths.agy_skills_dir(),
        ];
        let target = &skills[(client + 1) % 3];
        fs::create_dir_all(skills[client].parent().unwrap()).unwrap();
        symlink(target, &skills[client]).unwrap();

        assert_refused(&paths, "does not exist");
        assert!(!target.exists(), "{}", target.display());
    }
}

#[test]
fn agents_md_states_the_domain_skills_rule() {
    let (_, rest) = AGENTS_MD_TEMPLATE
        .split_once("\n## Domain skills\n")
        .expect("AGENTS.md.template has a Domain skills section");
    let section = rest.split("\n## ").next().unwrap();
    for needle in [
        "`loom-skills`",
        "`loom-frontend-design` before UI or visual work",
        "do not search for skills",
    ] {
        assert!(section.contains(needle), "Domain skills lost: {needle}");
    }
}

/// Lines a command skill may reword: the slash-command argument, the command
/// naming itself, and who wrote the plan.
const ADAPTED: [&str; 3] = ["$1", "this command", "your original plan"];

fn body(text: &str) -> &str {
    text.splitn(3, "---").nth(2).expect("frontmatter")
}

#[test]
fn command_skills_do_not_drift_from_their_commands() {
    for (path, command) in CLAUDE_COMMANDS {
        let name = format!("loom-{}", path.trim_end_matches(".md"));
        // `pressure` has its own per-client skill.
        if name == "loom-pressure" {
            continue;
        }
        let skill = body(asset_content(COMMAND_SKILLS, &format!("{name}/SKILL.md")));
        for line in body(command).lines() {
            if !ADAPTED.iter().any(|marker| line.contains(marker)) {
                assert!(skill.contains(line), "{name} drifted from {path}: {line}");
            }
        }
    }
    let skill = |name: &str| asset_content(COMMAND_SKILLS, &format!("{name}/SKILL.md"));
    for (name, needle) in [
        ("loom-address", "IF NEITHER REVIEW FILE EXISTS, STOP"),
        (
            "loom-address",
            "Never edit the plan's `## Pressure tests` section",
        ),
        (
            "loom-address",
            "planning-omissions.md at the root of the repo",
        ),
        ("loom-changelog", "do not guess a version"),
        ("loom-changelog", "Derive the group from"),
    ] {
        assert!(skill(name).contains(needle), "{name} lost: {needle}");
    }
}

/// A hooks file of the user's that cannot be written stops the install before
/// any client has anything new.
#[test]
fn an_unreadable_agy_hooks_file_leaves_nothing_half_installed() {
    for dangling in [false, true] {
        let temp = TempDir::new().unwrap();
        let paths = paths(&temp);
        let hooks = paths.gemini_dir.join("config/hooks.json");
        fs::create_dir_all(hooks.parent().unwrap()).unwrap();
        if dangling {
            symlink(temp.path().join("dotfiles/hooks.json"), &hooks).unwrap();
        } else {
            fs::write(&hooks, "{not json").unwrap();
        }

        assert_refused(&paths, "hooks.json");

        for dir in [&paths.claude_dir, &paths.codex_dir] {
            assert!(!dir.exists(), "{}", dir.display());
        }
        assert!(!paths.agy_skills_dir().exists());
    }
}
