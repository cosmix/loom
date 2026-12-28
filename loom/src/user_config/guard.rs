//! The `[guard]` section of `~/.loom/config.toml`. It has no project tier: an
//! agent can write project files, so one could lift its own restriction.

use super::{parse, ConfigValue, KeySpec, Origin, UserConfig};

/// The `[guard]` section as the file set it.
/// [`crate::fs::sensitive::SensitiveFiles`] validates each glob.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct GuardSection {
    sensitive_files_extra: Option<String>,
    sensitive_files_allow: Option<String>,
}

impl GuardSection {
    /// Parse the `[guard]` keys out of `doc`.
    pub(super) fn parse(doc: &parse::Doc) -> Self {
        Self {
            sensitive_files_extra: parse::get_string(doc, "guard", "sensitive_files_extra"),
            sensitive_files_allow: parse::get_string(doc, "guard", "sensitive_files_allow"),
        }
    }
}

impl UserConfig {
    /// The comma-separated `guard.sensitive_files_extra` globs; empty when unset.
    pub fn sensitive_files_extra(&self) -> &str {
        self.guard.sensitive_files_extra.as_deref().unwrap_or("")
    }

    /// The comma-separated `guard.sensitive_files_allow` globs; empty when unset.
    pub fn sensitive_files_allow(&self) -> &str {
        self.guard.sensitive_files_allow.as_deref().unwrap_or("")
    }

    /// The typed value and origin for a `guard.*` key, or `None` when `spec`
    /// is not one.
    pub(super) fn guard_value_of(&self, spec: &KeySpec) -> Option<(ConfigValue, Origin)> {
        let (text, set) = match spec.name {
            "guard.sensitive_files_extra" => (
                self.sensitive_files_extra(),
                &self.guard.sensitive_files_extra,
            ),
            "guard.sensitive_files_allow" => (
                self.sensitive_files_allow(),
                &self.guard.sensitive_files_allow,
            ),
            _ => return None,
        };
        let value = ConfigValue::Text(text.to_owned());
        Some((value, self.origin_of(set.as_ref())))
    }

    /// The `[guard]` block of `loom config --print`, ending with one newline.
    pub(super) fn guard_toml(&self) -> String {
        let literal = |text: &str| ConfigValue::Text(text.to_owned()).to_toml_literal();
        format!(
            "[guard]\nsensitive_files_extra = {}\nsensitive_files_allow = {}\n",
            literal(self.sensitive_files_extra()),
            literal(self.sensitive_files_allow())
        )
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::user_config::keys::{spec, ValueKind};
    use crate::user_config::workspace::backs;
    use crate::user_config::{
        load_strict, redirect_user_config, set, set_scoped, ConfigScope, ConfigValue, UserConfig,
    };

    const KEYS: [&str; 2] = ["guard.sensitive_files_extra", "guard.sensitive_files_allow"];

    #[test]
    fn a_project_file_cannot_supply_a_list() {
        for key in KEYS {
            let repo = tempfile::tempdir().unwrap();
            let user = tempfile::tempdir().unwrap();
            let _redirect = redirect_user_config(user.path().join("config.toml"));
            let work = repo.path().join(".loom/work");
            fs::create_dir_all(&work).unwrap();
            let spec = spec(key).unwrap();
            let text = format!("[guard]\n{} = \".env\"\n", spec.field);
            fs::write(work.join("config.toml"), text).unwrap();
            assert!(!backs(spec));
            let empty = ConfigValue::Text(String::new());
            assert_eq!(load_strict(repo.path(), spec).unwrap(), empty);
            let value = ConfigValue::Text(".env".into());
            let error = set_scoped(repo.path(), ConfigScope::Project, spec, &value).unwrap_err();
            assert!(error.to_string().contains("user-only"), "{error}");
        }
    }

    #[test]
    fn setting_validates_each_glob() {
        for key in KEYS {
            let spec = spec(key).unwrap();
            spec.parse("tests/fixtures/*.pem, .env.test").unwrap();
            spec.parse("secrets/, config/private/**, ~/keys/, /srv/keys/")
                .unwrap();
            spec.parse("").unwrap();
            for (raw, reason) in [
                ("a[", "not a valid glob"),
                ("*.{pem,key}", "braces"),
                ("**/*", "matches every file"),
                ("*/", "matches every file"),
                ("~/", "matches every file"),
            ] {
                let error = spec.parse(raw).unwrap_err().to_string();
                assert!(error.contains(key) && error.contains(reason), "{error}");
            }
        }
    }

    #[test]
    fn a_list_is_stored_as_one_string_and_empty_text_clears_it() {
        let user = tempfile::tempdir().unwrap();
        let path = user.path().join("config.toml");
        let _redirect = redirect_user_config(path.clone());
        for key in KEYS {
            let spec = spec(key).unwrap();
            assert_eq!(spec.kind, ValueKind::List);
            set(spec, ConfigValue::Text("a.sql,secrets/".into())).unwrap();
            let line = format!("{} = \"a.sql,secrets/\"", spec.field);
            assert!(fs::read_to_string(&path).unwrap().contains(&line));
            assert!(UserConfig::load().to_toml_string().contains(&line));
            set(spec, ConfigValue::Text(String::new())).unwrap();
            assert!(!fs::read_to_string(&path).unwrap().contains(spec.field));
        }
    }
}
