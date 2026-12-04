//! Start a hosted planner after its preflight checks pass.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{anyhow, ensure, Context, Result};

use crate::cli::PlanServeArgs;
use crate::context::untrusted::inline_safe;
use crate::fs::lexical::normalize_lexically;
use crate::planning::runtime::{
    create_runtime_dir, runtime_paths_under, server_runtime_paths, RuntimePaths,
};
use crate::planning::sandbox_switch;

use super::super::{
    install_stop_handler, launch, lifecycle, lock,
    prereq::{emit_hosted_warnings, ReadOnly},
    records::Records,
    serve_until_stopped, startup, AlreadyRunning, RunningServer,
};
use super::check::check;
use super::config::{HostedConfig, IdentityMode, ProviderKind};
use super::oplog::{emit, OpEvent};

const OPEN_WARNING: &str =
    "WARNING: no sign-in provider. Anyone who can reach this planner can join \
under any name and edit every feature. Set --provider to require sign-in.";
const HEADERS_WARNING: &str =
    "WARNING: identity headers are accepted from any address. Anyone who \
can reach this planner without going through the proxy can act as any person. Set --trusted-proxy \
to the proxy's address to prevent this.";

const ASSERTION_WARNING: &str =
    "WARNING: a sign-in token issued for another address of the same provider is accepted \
when the request names that address. Set --public-url, or set --trusted-proxy to the proxy's address.";

pub fn run_hosted(args: &PlanServeArgs) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let config = Arc::new(check(args, &cwd).map_err(|problems| {
        let lines: Vec<_> = problems
            .iter()
            .map(|line| format!("error: {}", inline_safe(line)))
            .collect();
        anyhow!("hosted planner configuration failed\n{}", lines.join("\n"))
    })?);
    let paths = runtime_paths(&config)?;
    create_runtime_dir(&paths)?;
    let ownership = acquire_ownership(&config.repository, &paths)?;
    let sandbox = sandbox_switch::load(&config.repository);
    lifecycle::set_hosted();
    let server = launch::start_hosted(
        Arc::clone(&config),
        paths,
        ownership,
        Box::new(move || {
            let read_only = ReadOnly::detect(sandbox);
            emit_hosted_warnings(read_only.problems());
            read_only
        }),
    )?;
    let drains = match install_stop_handler(&server) {
        Ok(drains) => drains,
        Err(error) => {
            let _ = server.stop();
            return Err(error);
        }
    };
    if let Err(error) = publish(&server, &config) {
        let _ = server.stop();
        return Err(error);
    }
    emit_start(&server, &config);
    serve_until_stopped(server, drains)
}

pub(super) fn runtime_paths(config: &HostedConfig) -> Result<RuntimePaths> {
    match &config.runtime_dir {
        Some(dir) => runtime_paths_under(dir, &config.repository),
        None => server_runtime_paths(&config.repository).map(|(paths, _)| paths),
    }
}

pub(super) fn check_runtime(config: &HostedConfig) -> Result<()> {
    let paths = runtime_paths(config)?;
    let planning_root = planning_root(&paths)?;
    ensure!(
        !config.repository.starts_with(&planning_root),
        "plan.repository is inside the planning runtime {}",
        planning_root.display()
    );
    ensure!(
        !planning_root.starts_with(&config.repository),
        "the planning runtime {} is inside plan.repository",
        planning_root.display()
    );
    create_runtime_dir(&paths)?;
    probe(&paths.dir)
}

pub(super) fn probe(dir: &Path) -> Result<()> {
    tempfile::Builder::new()
        .prefix(".loom-write-probe-")
        .tempfile_in(dir)
        .and_then(tempfile::NamedTempFile::close)
        .with_context(|| format!("cannot create and remove a probe file in {}", dir.display()))
}

/// Resolve existing symlinks before checking containment, even if `plan/` is absent.
fn planning_root(paths: &RuntimePaths) -> Result<PathBuf> {
    let path = std::path::absolute(&paths.planning_root)?;
    for ancestor in path.ancestors() {
        match ancestor.canonicalize() {
            Ok(resolved) => {
                let suffix = path.strip_prefix(ancestor)?;
                return normalize_lexically(&resolved.join(suffix))
                    .context("invalid planning runtime path");
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("cannot resolve the planning runtime"),
        }
    }
    Err(anyhow!(
        "cannot resolve the planning runtime {}",
        path.display()
    ))
}

pub(super) fn acquire_ownership(root: &Path, paths: &RuntimePaths) -> Result<Arc<lock::Ownership>> {
    let (default, _) = server_runtime_paths(root)?;
    create_runtime_dir(&default).context("cannot prepare the shared planner lock directory")?;
    let ownership = Arc::new(lock::Ownership::default());
    // The default path is shared with solo and with hosted invocations that use another
    // runtime. Session owner watches still need the record in the selected runtime.
    let shared = acquire(&default.lock)?;
    let same_dir = paths.dir.canonicalize()? == default.dir.canonicalize()?;
    if !same_dir {
        ownership.retain(acquire(&paths.lock)?);
    }
    ownership.retain(shared);
    Ok(ownership)
}

fn acquire(path: &Path) -> Result<lock::ServerLock> {
    match lock::acquire(path)? {
        lock::Acquired::Held(lock) => Ok(lock),
        lock::Acquired::Running(record) => {
            for line in startup::already_running_lines_for_hosted_start(&record) {
                eprintln!("{line}");
            }
            Err(AlreadyRunning.into())
        }
    }
}

fn publish(server: &RunningServer, config: &HostedConfig) -> Result<()> {
    let url = config
        .public_url
        .as_ref()
        .map_or_else(|| format!("http://{}", server.local), ToString::to_string);
    server
        .ownership
        .publish(&url, None)
        .context("cannot publish hosted server startup")
}

fn emit_start(server: &RunningServer, config: &HostedConfig) {
    let records = Records::of(&server.ctx);
    let reset = records
        .as_ref()
        .map_or(&[][..], |records| records.reset_parts());
    let backup = records
        .as_ref()
        .and_then(|records| records.backup())
        .map(|path| path.display().to_string());
    emit(&OpEvent::Start {
        version: crate::version::VERSION.into(),
        listen: server.local.to_string(),
        public_url: config.public_url.as_ref().map(ToString::to_string),
        provider: provider_name(config).into(),
        records_reset: reset.to_vec(),
        records_backup: backup.clone(),
    });
    if let Some(message) = identity_warning(config) {
        emit(&OpEvent::Warning {
            message: message.into(),
        });
    }
    if !reset.is_empty() {
        let mut message = format!("Records reset: {}", reset.join(", "));
        if let Some(backup) = backup {
            message.push_str(&format!(". Backup: {backup}"));
        }
        emit(&OpEvent::Note { message });
    }
}

fn identity_warning(config: &HostedConfig) -> Option<&'static str> {
    match &config.provider {
        None => Some(OPEN_WARNING),
        Some(provider)
            if provider.mode == IdentityMode::Headers && config.trusted_proxies.is_empty() =>
        {
            Some(HEADERS_WARNING)
        }
        Some(provider)
            if provider.mode == IdentityMode::Assertion
                && config.public_url.is_none()
                && config.trusted_proxies.is_empty() =>
        {
            Some(ASSERTION_WARNING)
        }
        _ => None,
    }
}

fn provider_name(config: &HostedConfig) -> &'static str {
    match config.provider.as_ref().map(|provider| provider.kind) {
        Some(ProviderKind::Pomerium) => "pomerium",
        Some(ProviderKind::EntraAppProxy) => "entra-app-proxy",
        Some(ProviderKind::Authelia) => "authelia",
        Some(ProviderKind::TraefikForwardAuth) => "traefik-forward-auth",
        Some(ProviderKind::Oauth2Proxy) => "oauth2-proxy",
        None => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_headers_warnings_depend_on_identity_and_proxy() {
        let mut config = HostedConfig::for_tests(PathBuf::new());
        assert_eq!(identity_warning(&config), None);
        config.trusted_proxies.clear();
        assert_eq!(identity_warning(&config), Some(HEADERS_WARNING));
        config.public_url = Some("https://planner.example".parse().unwrap());
        assert_eq!(identity_warning(&config), Some(HEADERS_WARNING));
        config.provider = None;
        assert_eq!(identity_warning(&config), Some(OPEN_WARNING));
    }

    #[test]
    fn warns_for_assertions_only_without_pin_and_proxies() {
        let mut config = HostedConfig::for_tests(PathBuf::new());
        config.provider.as_mut().unwrap().mode = IdentityMode::Assertion;
        for pinned in [false, true] {
            config.public_url = pinned.then(|| "https://planner.example".parse().unwrap());
            for trusted in [false, true] {
                config.trusted_proxies = if trusted {
                    vec!["127.0.0.1".parse().unwrap()]
                } else {
                    vec![]
                };
                let warning = identity_warning(&config);
                if pinned || trusted {
                    assert_eq!(warning, None);
                } else {
                    let message = warning.unwrap();
                    assert!(message.starts_with("WARNING: "));
                    assert!(
                        message.contains("--public-url") && message.contains("--trusted-proxy")
                    );
                }
            }
        }
    }
}
