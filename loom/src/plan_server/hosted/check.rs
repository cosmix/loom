//! Validate hosted startup settings and report independent problems together.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::Duration;

use url::Url;

use crate::cli::PlanServeArgs;
use crate::fs::locking::plan_lock_dir;
use crate::plan_session::web_fetch::{FetchMode, FetchPolicy};
use crate::user_config::ConfigValue;

use super::config::{HostedConfig, IpNet};
use super::run::{check_runtime, probe};

mod provider;
mod settings;

use provider::provider;
use settings::Settings;

pub fn check(args: &PlanServeArgs, cwd: &Path) -> Result<HostedConfig, Vec<String>> {
    let mut problems = Vec::new();
    let (settings, repository, repository_resolved) = Settings::load(cwd, &mut problems);
    let values = settings.with_flags(args);
    let explicit_runtime = values.text("plan.runtime_dir").and_then(|path| {
        record(
            std::path::absolute(cwd.join(path)),
            "plan.runtime_dir",
            &mut problems,
        )
    });
    let check_paths = repository_resolved || explicit_runtime.is_some();
    let config = assemble(&values, repository, explicit_runtime, cwd, &mut problems);
    if check_paths {
        record(check_runtime(&config), "plan.runtime_dir", &mut problems);
    }
    record(
        plan_lock_dir().and_then(|dir| probe(&dir)),
        "plan save lock directory",
        &mut problems,
    );
    if problems.is_empty() {
        Ok(config)
    } else {
        Err(problems)
    }
}

fn assemble(
    values: &Settings,
    repository: PathBuf,
    runtime_dir: Option<PathBuf>,
    cwd: &Path,
    problems: &mut Vec<String>,
) -> HostedConfig {
    let public_url = checked_url(values, "plan.public_url", problems);
    let sign_out_url =
        checked_url(values, "plan.sign_out_url", problems).map(|url| url.to_string());
    let trusted_proxies = list(values.text("plan.trusted_proxies"))
        .into_iter()
        .filter_map(|entry| {
            record(
                entry.parse::<IpNet>(),
                values.label("plan.trusted_proxies"),
                problems,
            )
        })
        .collect();
    let provider = provider(values, public_url.as_ref(), cwd, problems);
    HostedConfig {
        listen: listen(values, problems),
        port_fixed: values.is_set("plan.port"),
        public_url,
        provider,
        trusted_proxies,
        sign_out_url,
        repository,
        runtime_dir,
        superowners: list(values.text("plan.superowners")),
        version_pause: Duration::from_secs(values.number("plan.version_pause_secs").into()),
        inbox_read_period: Duration::from_secs(
            u64::from(values.number("plan.inbox_read_days")) * 86_400,
        ),
        claude_turns: values.number("plan.claude_turns"),
        web_fetch: fetch_policy(values, problems),
        summaries_auto: values.value("plan.summaries_auto") == Some(ConfigValue::Bool(true)),
    }
}

fn listen(values: &Settings, problems: &mut Vec<String>) -> SocketAddr {
    let port = record(
        u16::try_from(values.number("plan.port")),
        "plan.port",
        problems,
    )
    .unwrap_or_default();
    let host = values
        .text("plan.host")
        .and_then(|host| record(host.parse::<IpAddr>(), values.label("plan.host"), problems))
        .unwrap_or(Ipv4Addr::UNSPECIFIED.into());
    SocketAddr::new(host, port)
}

fn list(text: Option<&str>) -> Vec<String> {
    text.unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect()
}

fn checked_url(values: &Settings, name: &str, problems: &mut Vec<String>) -> Option<Url> {
    values.text(name).and_then(|text| {
        let parsed = Url::parse(text).ok().filter(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.has_host()
                && has_scheme(text, url.scheme())
        });
        if parsed.is_none() {
            problems.push(format!(
                "{}: expected an http:// or https:// URL with a host",
                values.label(name)
            ));
        }
        parsed
    })
}

fn has_scheme(text: &str, scheme: &str) -> bool {
    text.split_once("://")
        .is_some_and(|(prefix, _)| prefix.eq_ignore_ascii_case(scheme))
}

fn fetch_policy(values: &Settings, problems: &mut Vec<String>) -> FetchPolicy {
    let mode = fetch_mode(values, problems);
    record(
        FetchPolicy::validated(mode, &list(values.text("plan.web_fetch_hosts"))),
        "plan.web_fetch_hosts",
        problems,
    )
    .unwrap_or_default()
}

/// The mode `plan.web_fetch_mode` names; an unknown one is a problem, never the Ask mode.
fn fetch_mode(values: &Settings, problems: &mut Vec<String>) -> FetchMode {
    let name = "plan.web_fetch_mode";
    let value = values.value(name);
    let text = match &value {
        Some(ConfigValue::Text(text)) => text.as_str(),
        _ => "ask",
    };
    match text {
        "ask" => FetchMode::Ask,
        "listed" => FetchMode::Listed,
        "only" => FetchMode::Only,
        "always" => FetchMode::Always,
        "never" => FetchMode::Never,
        other => {
            problems.push(format!(
                "{}: unknown web fetch mode {other:?}; expected ask, listed, only, always or never",
                values.label(name)
            ));
            FetchMode::Ask
        }
    }
}

fn record<T, E: std::fmt::Display>(
    result: Result<T, E>,
    setting: &str,
    problems: &mut Vec<String>,
) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            problems.push(format!("{setting}: {error:#}"));
            None
        }
    }
}
