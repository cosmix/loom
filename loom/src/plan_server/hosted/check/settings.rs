use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::cli::PlanServeArgs;
use crate::fs::work_dir::PlanConfig;
use crate::user_config::keys::{ValueKind, KEYS};
use crate::user_config::keys_hosted::HOSTED_KEYS;
use crate::user_config::workspace::Workspace;
use crate::user_config::{self, ConfigValue, UserConfig};

use super::super::super::root;
use super::record;

#[derive(Default)]
pub(super) struct Settings(BTreeMap<&'static str, (ConfigValue, &'static str)>);

impl Settings {
    pub(super) fn load(cwd: &Path, problems: &mut Vec<String>) -> (Self, PathBuf, bool) {
        let mut settings = Self::default();
        // Read the user tier first: it names the checkout that owns the project tier.
        let user = record(
            user_config::read_user_toml(),
            "user configuration",
            problems,
        )
        .flatten();
        settings.apply(
            user.as_ref().and_then(|doc| doc.get("plan")),
            false,
            problems,
        );
        let source = settings
            .text("plan.repository")
            .map_or_else(|| cwd.to_path_buf(), |path| cwd.join(path));
        let repository = record(root::resolve_project(&source), "plan.repository", problems);
        if let Some(repository) = &repository {
            let project = record(
                Workspace::open(repository),
                "project configuration",
                problems,
            );
            settings.apply(
                project
                    .flatten()
                    .as_ref()
                    .and_then(|ws| ws.raw_section("plan")),
                true,
                problems,
            );
        }
        settings.validate_numbers(problems);
        let repository_resolved = repository.is_some();
        (settings, repository.unwrap_or(source), repository_resolved)
    }

    pub(super) fn is_set(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub(super) fn with_flags(mut self, args: &PlanServeArgs) -> Self {
        self.flag(
            "plan.host",
            "--host",
            args.host.map(|ip| ConfigValue::Text(ip.to_string())),
        );
        self.flag(
            "plan.port",
            "--port",
            args.port.map(|port| ConfigValue::Number(port.into())),
        );
        for (name, flag, value) in [
            ("plan.provider", "--provider", args.provider.as_ref()),
            ("plan.public_url", "--public-url", args.public_url.as_ref()),
            (
                "plan.sign_out_url",
                "--sign-out-url",
                args.sign_out_url.as_ref(),
            ),
        ] {
            self.flag(
                name,
                flag,
                value
                    .filter(|text| !text.is_empty())
                    .cloned()
                    .map(ConfigValue::Text),
            );
        }
        if !args.trusted_proxy.is_empty() {
            self.flag(
                "plan.trusted_proxies",
                "--trusted-proxy",
                Some(ConfigValue::Text(args.trusted_proxy.join(","))),
            );
        }
        self
    }

    fn apply(&mut self, value: Option<&toml::Value>, project: bool, problems: &mut Vec<String>) {
        let Some(value) = value else { return };
        let section = if project { "[planning]" } else { "[plan]" };
        let Some(table) = value.as_table() else {
            problems.push(format!("{section}: expected a table"));
            return;
        };
        for (field, raw) in table {
            let spec = KEYS
                .iter()
                .find(|spec| spec.section == "plan" && spec.field == field);
            match spec {
                Some(spec) if project && spec.name == "plan.repository" => {
                    problems.push("plan.repository: read from the user file only".into());
                }
                Some(spec) => {
                    let parsed = ConfigValue::from_toml_value(&spec.kind, spec.name, raw);
                    match parsed {
                        Ok(ConfigValue::Text(text)) if text.is_empty() => {}
                        Ok(value) => {
                            self.0.insert(spec.name, (value, spec.name));
                        }
                        Err(error) => problems.push(format!("{error:#} in {section}")),
                    }
                }
                None if !project || unknown_project_field(field) => {
                    problems.push(format!("plan.{field}: unknown key in {section}"));
                }
                _ => {}
            }
        }
    }

    pub(super) fn text(&self, name: &str) -> Option<&str> {
        match self.0.get(name) {
            Some((ConfigValue::Text(text), _)) => Some(text),
            _ => None,
        }
    }

    pub(super) fn value(&self, name: &str) -> Option<ConfigValue> {
        self.0
            .get(name)
            .map(|(value, _)| value.clone())
            .or_else(|| {
                HOSTED_KEYS
                    .iter()
                    .find(|spec| spec.name == name)
                    .map(|spec| UserConfig::default().value_of(spec).0)
            })
    }

    fn validate_numbers(&self, problems: &mut Vec<String>) {
        for spec in HOSTED_KEYS
            .iter()
            .filter(|spec| matches!(spec.kind, ValueKind::Number))
        {
            if self.numeric_value(spec.name).is_none() {
                problems.push(format!("{}: expected a number", spec.name));
            }
        }
    }

    fn numeric_value(&self, name: &str) -> Option<u32> {
        match self.value(name) {
            Some(ConfigValue::Number(number)) => Some(number),
            _ => None,
        }
    }

    pub(super) fn number(&self, name: &str) -> u32 {
        // Loading has already reported any missing numeric value.
        self.numeric_value(name).unwrap_or_default()
    }

    pub(super) fn label<'a>(&self, name: &'a str) -> &'a str {
        self.0.get(name).map_or(name, |(_, label)| *label)
    }

    fn flag(&mut self, name: &'static str, flag: &'static str, value: Option<ConfigValue>) {
        if let Some(value) = value {
            self.0.entry(name).or_insert((value, flag));
        }
    }
}

fn unknown_project_field(field: &str) -> bool {
    // The value is immaterial: ask the typed project parser about the field name.
    let sample = toml::Table::from_iter([(field.to_owned(), toml::Value::Boolean(false))]);
    toml::to_string(&sample).is_ok_and(|body| {
        PlanConfig::from_section_toml(&body)
            .is_err_and(|error| error.to_string().contains("unknown field"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_project_repository_reports_a_problem_and_keeps_user_value() {
        let user: toml::Value = toml::from_str("[plan]\nrepository = 'user'").unwrap();
        let project: toml::Value = toml::from_str("[planning]\nrepository = 'project'").unwrap();
        let mut settings = Settings::default();
        let mut problems = Vec::new();
        settings.apply(user.get("plan"), false, &mut problems);
        settings.apply(project.get("planning"), true, &mut problems);
        assert_eq!(settings.text("plan.repository"), Some("user"));
        assert_eq!(problems, ["plan.repository: read from the user file only"]);
    }

    #[test]
    fn test_invalid_numeric_value_reports_a_problem_without_panicking() {
        let mut settings = Settings::default();
        settings.0.insert(
            "plan.port",
            (ConfigValue::Text("invalid".into()), "plan.port"),
        );
        let mut problems = Vec::new();
        settings.validate_numbers(&mut problems);
        assert_eq!(problems, ["plan.port: expected a number"]);
        assert_eq!(settings.number("plan.port"), 0);
    }
}
