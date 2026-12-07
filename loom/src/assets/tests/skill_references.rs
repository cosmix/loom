//! A skill's `references/` directory ships with the skill: the build embeds
//! every file under a `loom-*` skill directory, and install keeps the nested
//! path, so a `SKILL.md` link such as `references/sandbox.md` resolves after
//! install.

use super::{install, paths};
use crate::assets::SKILLS;
use crate::skills::{SkillLayout, CATALOG_DIR_NAME};
use tempfile::TempDir;

const REFERENCES_PREFIX: &str = "loom-plan-writer/references/";
const FRONTEND_DESIGN: &str = "loom-frontend-design";

/// Every `references/<file>.md` path a skill's `SKILL.md` names, as asset keys.
fn named_references(skill: &str) -> Vec<String> {
    let key = format!("{skill}/SKILL.md");
    let (_, body) = SKILLS.iter().find(|(path, _)| *path == key).unwrap();
    let mut named: Vec<String> = body
        .split("`references/")
        .skip(1)
        .filter_map(|rest| rest.split('`').next())
        .filter(|file| file.ends_with(".md"))
        .map(|file| format!("{skill}/references/{file}"))
        .collect();
    named.sort();
    named.dedup();
    named
}

#[test]
fn frontend_design_names_only_embedded_references() {
    let prefix = format!("{FRONTEND_DESIGN}/references/");
    let embedded: Vec<&str> = SKILLS
        .iter()
        .map(|(key, _)| *key)
        .filter(|key| key.starts_with(&prefix))
        .collect();
    let named = named_references(FRONTEND_DESIGN);

    assert!(
        !embedded.is_empty(),
        "SKILLS must embed {prefix}*.md: none found"
    );
    assert!(!named.is_empty(), "SKILL.md must name its reference files");
    for key in &named {
        assert!(
            embedded.contains(&key.as_str()),
            "SKILL.md names {key}, which SKILLS does not embed: {embedded:?}"
        );
    }
    for key in &embedded {
        assert!(
            named.iter().any(|name| name == key),
            "{key} is embedded but SKILL.md never says when to read it"
        );
    }
}

#[test]
fn installed_frontend_design_keeps_the_references_directory() {
    for (layout, parent) in [
        (SkillLayout::Core, CATALOG_DIR_NAME),
        (SkillLayout::All, "skills"),
    ] {
        let temp = TempDir::new().unwrap();
        install(&temp, layout);

        let paths = paths(&temp);
        for root in [paths.claude_dir, paths.codex_dir] {
            for key in named_references(FRONTEND_DESIGN) {
                let reference = root.join(parent).join(&key);
                let (_, expected) = SKILLS.iter().find(|(path, _)| *path == key).unwrap();
                assert_eq!(
                    std::fs::read_to_string(&reference).unwrap(),
                    *expected,
                    "{} must be installed intact beside SKILL.md",
                    reference.display()
                );
            }
        }
    }
}

#[test]
fn plan_writer_references_are_embedded() {
    let references: Vec<&str> = SKILLS
        .iter()
        .map(|(key, _)| *key)
        .filter(|key| key.starts_with(REFERENCES_PREFIX))
        .collect();

    assert!(
        !references.is_empty(),
        "SKILLS must embed loom-plan-writer/references/*.md"
    );
    for name in ["sandbox.md", "plan-template.md"] {
        let key = format!("{REFERENCES_PREFIX}{name}");
        assert!(
            references.contains(&key.as_str()),
            "SKILLS is missing {key}: {references:?}"
        );
    }
}

#[test]
fn installed_plan_writer_keeps_the_references_directory() {
    let temp = TempDir::new().unwrap();
    install(&temp, SkillLayout::Core);

    let paths = paths(&temp);
    for root in [paths.claude_dir, paths.codex_dir] {
        for name in ["sandbox.md", "plan-template.md"] {
            let key = format!("{REFERENCES_PREFIX}{name}");
            let reference = root.join("skills").join(&key);
            let (_, expected) = SKILLS.iter().find(|(path, _)| *path == key).unwrap();
            assert_eq!(
                std::fs::read_to_string(&reference).unwrap(),
                *expected,
                "{} must be installed intact beside SKILL.md",
                reference.display()
            );
        }
    }
}
