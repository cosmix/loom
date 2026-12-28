//! The `[guard]` section of `~/.loom/config.toml`. It has no project tier: an
//! agent can write project files, so one could lift its own restriction.

use super::{parse, ConfigValue, KeySpec, Origin, UserConfig};

/// The `[guard]` section as the file set it.
/// [`crate::fs::sensitive::SensitiveFiles`] validates each glob.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct GuardSection {
    sensitive_files_allow: Option<String>,
}

impl GuardSection {
    /// Parse the `[guard]` keys out of `doc`.
    pub(super) fn parse(doc: &parse::Doc) -> Self {
        Self {
            sensitive_files_allow: parse::get_string(doc, "guard", "sensitive_files_allow"),
        }
    }
}

impl UserConfig {
    /// The comma-separated `guard.sensitive_files_allow` globs; empty when unset.
    pub fn sensitive_files_allow(&self) -> &str {
        self.guard.sensitive_files_allow.as_deref().unwrap_or("")
    }

    /// The typed value and origin for a `guard.*` key, or `None` when `spec`
    /// is not one.
    pub(super) fn guard_value_of(&self, spec: &KeySpec) -> Option<(ConfigValue, Origin)> {
        match spec.name {
            "guard.sensitive_files_allow" => Some((
                ConfigValue::Text(self.sensitive_files_allow().to_owned()),
                self.origin_of(self.guard.sensitive_files_allow.as_ref()),
            )),
            _ => None,
        }
    }

    /// The `[guard]` block of `loom config --print`, ending with one newline.
    pub(super) fn guard_toml(&self) -> String {
        let value = ConfigValue::Text(self.sensitive_files_allow().to_owned());
        format!(
            "[guard]\nsensitive_files_allow = {}\n",
            value.to_toml_literal()
        )
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::user_config::keys::spec;
    use crate::user_config::workspace::backs;
    use crate::user_config::{
        load_strict, redirect_user_config, set_scoped, ConfigScope, ConfigValue,
    };

    const KEY: &str = "guard.sensitive_files_allow";

    #[test]
    fn a_project_file_cannot_supply_the_allow_list() {
        let repo = tempfile::tempdir().unwrap();
        let user = tempfile::tempdir().unwrap();
        let _redirect = redirect_user_config(user.path().join("config.toml"));
        let work = repo.path().join(".loom/work");
        fs::create_dir_all(&work).unwrap();
        let text = "[guard]\nsensitive_files_allow = \".env\"\n";
        fs::write(work.join("config.toml"), text).unwrap();
        let spec = spec(KEY).unwrap();
        assert!(!backs(spec));
        let empty = ConfigValue::Text(String::new());
        assert_eq!(load_strict(repo.path(), spec).unwrap(), empty);
        let value = ConfigValue::Text(".env".into());
        let error = set_scoped(repo.path(), ConfigScope::Project, spec, &value).unwrap_err();
        assert!(error.to_string().contains("user-only"), "{error}");
    }

    #[test]
    fn setting_validates_each_glob() {
        let spec = spec(KEY).unwrap();
        spec.parse("tests/fixtures/*.pem, .env.test").unwrap();
        spec.parse("").unwrap();
        for (raw, reason) in [("a[", "not a valid glob"), ("**/*", "matches every file")] {
            let error = spec.parse(raw).unwrap_err().to_string();
            assert!(error.contains(KEY) && error.contains(reason), "{error}");
        }
    }
}
