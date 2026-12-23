//! Read and update settings at the user or project tier.

use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::fs::work_dir::PlanConfig;

use super::plan_hosted::{read_tiers, Tiers};
use super::workspace::{self, setting, Workspace};
use super::{config_path, read_user_toml, set, write, ConfigValue, KeySpec, Origin, UserConfig};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigScope {
    User,
    Project,
}

/// Set one key at the requested tier. `base` is the project root.
pub fn set_scoped(
    base: &Path,
    scope: ConfigScope,
    spec: &KeySpec,
    value: &ConfigValue,
) -> Result<()> {
    set_scoped_all(base, scope, &[(spec, value)])
}

/// Apply the entries to one config file in a single atomic update.
pub fn set_scoped_all(
    base: &Path,
    scope: ConfigScope,
    entries: &[(&KeySpec, &ConfigValue)],
) -> Result<()> {
    const NO_PROJECT_SCOPE: &str = "no .loom/work in this tree to write the project scope to";
    if entries.is_empty() {
        return Ok(());
    }
    let user_only = entries.iter().find(|(spec, _)| !workspace::backs(spec));
    if let Some((spec, _)) = user_only.filter(|_| scope == ConfigScope::Project) {
        Workspace::open(base)?.context(NO_PROJECT_SCOPE)?;
        bail!("{} is a user-only key: it has no project scope", spec.name);
    }
    for &(spec, value) in entries {
        value.clone().checked(&spec.kind, spec.name)?;
    }
    match (scope, entries) {
        (ConfigScope::User, [(spec, value)]) => set(spec, (*value).clone()).map(|_| ()),
        (ConfigScope::User, _) => write::set_all(entries),
        (ConfigScope::Project, _) => {
            let workspace = Workspace::open(base)?.context(NO_PROJECT_SCOPE)?;
            workspace.write_all(entries)
        }
    }
}

/// Report which file explicitly supplies the key, if any.
pub fn source_of(base: &Path, spec: &KeySpec) -> Option<ConfigScope> {
    if workspace::backs(spec)
        && Workspace::open(base)
            .ok()
            .flatten()
            .is_some_and(|workspace| workspace.has_key(spec))
    {
        Some(ConfigScope::Project)
    } else {
        (UserConfig::load().value_of(spec).1 == Origin::Set).then_some(ConfigScope::User)
    }
}

/// Resolve one key and report invalid explicit values instead of using a fallback.
pub fn load_strict(base: &Path, spec: &KeySpec) -> Result<ConfigValue> {
    let tiers = if !workspace::backs(spec) {
        Tiers {
            user: read_user_toml()?.and_then(|doc| doc.get(spec.section).cloned()),
            project: None,
        }
    } else if spec.section == "plan" {
        let tiers = read_tiers(base)?;
        if let Some(section) = &tiers.project {
            let path = base.join(".loom/work/config.toml");
            section.clone().try_into::<PlanConfig>().map_err(|error| {
                anyhow::anyhow!("invalid [planning] section in {}: {error}", path.display())
            })?;
        }
        tiers
    } else {
        Tiers::read(base, spec.section)?
    };
    if let Some(value) = setting(tiers.project.as_ref(), spec) {
        let path = base.join(".loom/work/config.toml");
        return parse_value(spec, value, &path);
    }
    if let Some(value) = setting(tiers.user.as_ref(), spec) {
        return parse_value(spec, value, &config_path()?);
    }
    Ok(UserConfig::default().value_of(spec).0)
}

fn parse_value(spec: &KeySpec, value: &toml::Value, path: &Path) -> Result<ConfigValue> {
    ConfigValue::from_toml_value(&spec.kind, spec.name, value)
        .map_err(|error| anyhow::anyhow!("{error} in {}", path.display()))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use tempfile::tempdir;

    use super::*;
    use crate::user_config::{keys::spec, redirect_user_config};

    fn project_file(base: &Path, text: &str) -> PathBuf {
        let work = base.join(".loom/work");
        fs::create_dir_all(&work).unwrap();
        let path = work.join("config.toml");
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn test_set_scoped_all_updates_both_keys_at_either_tier() {
        let repo = tempdir().unwrap();
        let user = tempdir().unwrap();
        let user_file = user.path().join("config.toml");
        let _redirect = redirect_user_config(user_file.clone());
        let project_file = project_file(repo.path(), "[plan]\nplan_id = \"kept\"\n");
        let mode = spec("plan.web_fetch_mode").unwrap();
        let hosts = spec("plan.web_fetch_hosts").unwrap();
        let listed = ConfigValue::Text("listed".into());
        let allowed = ConfigValue::Text("example.com".into());
        for (scope, path, table) in [
            (ConfigScope::User, user_file, "plan"),
            (ConfigScope::Project, project_file, "planning"),
        ] {
            set_scoped_all(repo.path(), scope, &[(mode, &listed), (hosts, &allowed)]).unwrap();
            let doc: toml::Value = toml::from_str(&fs::read_to_string(path).unwrap()).unwrap();
            assert_eq!(doc[table]["web_fetch_mode"].as_str(), Some("listed"));
            assert_eq!(doc[table]["web_fetch_hosts"].as_str(), Some("example.com"));
            if scope == ConfigScope::Project {
                assert_eq!(doc["plan"]["plan_id"].as_str(), Some("kept"));
            }
        }
    }

    #[test]
    fn test_set_scoped_all_preserves_read_only_files() {
        let repo = tempdir().unwrap();
        let user = tempdir().unwrap();
        let user_file = user.path().join("config.toml");
        let _redirect = redirect_user_config(user_file.clone());
        let previous = "web_fetch_mode = \"ask\"\nweb_fetch_hosts = \"old.example.com\"\n";
        fs::write(&user_file, format!("[plan]\n{previous}")).unwrap();
        let project_file = project_file(repo.path(), &format!("[planning]\n{previous}"));
        let mode = spec("plan.web_fetch_mode").unwrap();
        let hosts = spec("plan.web_fetch_hosts").unwrap();
        let listed = ConfigValue::Text("listed".into());
        let allowed = ConfigValue::Text("example.com".into());
        for (scope, path) in [
            (ConfigScope::User, user_file),
            (ConfigScope::Project, project_file),
        ] {
            let mut permissions = fs::metadata(&path).unwrap().permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&path, permissions).unwrap();
            let before = fs::read_to_string(&path).unwrap();
            let error = set_scoped_all(repo.path(), scope, &[(mode, &listed), (hosts, &allowed)])
                .unwrap_err();
            assert!(format!("{error:#}").contains("read-only"));
            assert_eq!(fs::read_to_string(path).unwrap(), before);
        }
    }

    #[test]
    fn test_set_scoped_all_rejects_a_key_without_project_scope() {
        let repo = tempdir().unwrap();
        let text = "[planning]\nclaude_turns = 4\n";
        let path = project_file(repo.path(), text);
        let turns = spec("plan.claude_turns").unwrap();
        let check = spec("update.check").unwrap();
        let entries = [
            (turns, &ConfigValue::Number(6)),
            (check, &ConfigValue::Bool(false)),
        ];
        let error = set_scoped_all(repo.path(), ConfigScope::Project, &entries).unwrap_err();
        assert_eq!(
            error.to_string(),
            "update.check is a user-only key: it has no project scope"
        );
        assert_eq!(fs::read_to_string(path).unwrap(), text);

        let bare = tempdir().unwrap();
        let error = set_scoped_all(bare.path(), ConfigScope::Project, &entries).unwrap_err();
        assert_eq!(
            error.to_string(),
            "no .loom/work in this tree to write the project scope to"
        );
    }

    #[test]
    fn test_load_strict_resolves_empty_project_string_to_the_user_tier() {
        let repo = tempdir().unwrap();
        let user = tempdir().unwrap();
        let _redirect = redirect_user_config(user.path().join("config.toml"));
        let spec = spec("plan.public_url").unwrap();
        let user_value = ConfigValue::Text("https://user.example.com".into());
        let project_value = ConfigValue::Text("https://project.example.com".into());
        let empty = ConfigValue::Text(String::new());

        assert_eq!(source_of(repo.path(), spec), None);
        assert_eq!(load_strict(repo.path(), spec).unwrap(), empty);
        assert!(set_scoped(repo.path(), ConfigScope::Project, spec, &project_value).is_err());
        set_scoped(repo.path(), ConfigScope::User, spec, &user_value).unwrap();
        assert_eq!(source_of(repo.path(), spec), Some(ConfigScope::User));

        let path = project_file(repo.path(), "[planning]\npublic_url = \"\"\n");
        assert_eq!(load_strict(repo.path(), spec).unwrap(), user_value);
        assert_eq!(source_of(repo.path(), spec), Some(ConfigScope::User));
        let workspace = Workspace::open(repo.path()).unwrap().unwrap();
        assert_eq!(workspace.value_of(spec).unwrap(), user_value);
        set_scoped(repo.path(), ConfigScope::Project, spec, &project_value).unwrap();
        assert_eq!(load_strict(repo.path(), spec).unwrap(), project_value);
        assert_eq!(source_of(repo.path(), spec), Some(ConfigScope::Project));
        set_scoped(repo.path(), ConfigScope::Project, spec, &empty).unwrap();
        assert!(!fs::read_to_string(path).unwrap().contains("public_url"));
        assert_eq!(load_strict(repo.path(), spec).unwrap(), user_value);
    }

    #[test]
    fn test_load_strict_names_the_file_with_the_invalid_value() {
        let repo = tempdir().unwrap();
        let user = tempdir().unwrap();
        let user_file = user.path().join("config.toml");
        let _redirect = redirect_user_config(user_file.clone());
        fs::write(&user_file, "[plan]\nweb_fetch_mode = 1\n").unwrap();
        let spec = spec("plan.web_fetch_mode").unwrap();
        assert_strict_error(repo.path(), spec, &user_file);

        let project_file = project_file(repo.path(), "[planning]\nweb_fetch_mode = \"listed\"\n");
        assert_eq!(
            load_strict(repo.path(), spec).unwrap(),
            ConfigValue::Text("listed".into())
        );
        fs::write(&project_file, "[planning]\nweb_fetch_mode = 1\n").unwrap();
        assert_strict_error(repo.path(), spec, &project_file);
    }

    #[test]
    fn strict_read_rejects_unknown_planning_field() {
        let repo = tempdir().unwrap();
        let user = tempdir().unwrap();
        let _redirect = redirect_user_config(user.path().join("config.toml"));
        let path = project_file(repo.path(), "[planning]\nunknown_field = true\n");
        let err = load_strict(repo.path(), spec("plan.claude_turns").unwrap())
            .unwrap_err()
            .to_string();
        assert!(err.contains(path.to_str().unwrap()), "{err}");
        assert!(err.contains("unknown_field"), "{err}");
    }

    fn assert_strict_error(base: &Path, spec: &KeySpec, path: &Path) {
        let error = load_strict(base, spec).unwrap_err().to_string();
        assert!(error.contains(spec.name), "{error}");
        assert!(error.contains(path.to_str().unwrap()), "{error}");
    }
}
