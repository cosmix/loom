//! The planner's `WebFetch` policy (Settings → Web fetches): a mode and a domain allowlist
//! kept in loom's configuration. Every browser can read it. Only the solo holder can change it.
//!
//! The bridge reads the policy from the shared cell at each fetch request, so a change applies
//! to a running session from its next request.

mod routes;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod tests;

pub use routes::routes;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{anyhow, bail};
use serde::Serialize;

use super::context::PlanContext;
use super::lifecycle::{line, safe};
use crate::plan_session::web_fetch::{FetchMode, FetchPolicy, FetchPolicyCell};
use crate::user_config::{self, keys::spec, ConfigScope, ConfigValue};

const MODE_KEY: &str = "plan.web_fetch_mode";
const HOSTS_KEY: &str = "plan.web_fetch_hosts";

/// The policy the bridge reads, and where it is saved.
pub struct WebFetchSettings {
    cell: FetchPolicyCell,
    root: PathBuf,
    /// The policy's revision, held across each save so two changes never interleave their
    /// writes. It counts the changes since the server started; a browser sends the revision
    /// it read, and a change made since is refused instead of overwritten with a stale copy.
    saving: Mutex<u64>,
}

/// The policy with the revision a change to it must name.
#[derive(Serialize)]
pub struct PolicyView {
    #[serde(flatten)]
    policy: FetchPolicy,
    revision: u64,
}

/// Why a change was not applied.
#[derive(Debug)]
pub enum ReplaceError {
    /// The policy changed since the revision the browser read.
    Stale,
    Save(anyhow::Error),
}

impl WebFetchSettings {
    fn load(root: &Path, policy: FetchPolicy) -> WebFetchSettings {
        let cell = FetchPolicyCell::default();
        cell.set(policy);
        WebFetchSettings {
            cell,
            root: root.to_path_buf(),
            saving: Mutex::new(0),
        }
    }

    pub fn current(&self) -> FetchPolicy {
        self.cell.get()
    }

    /// The policy and its revision, read together.
    pub fn view(&self) -> PolicyView {
        let revision = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        PolicyView {
            policy: self.cell.get(),
            revision: *revision,
        }
    }

    /// Save `policy`, then apply it: a policy that cannot be saved is not applied, and one
    /// built on a revision other than the current is not saved.
    pub fn replace(&self, policy: FetchPolicy, based_on: u64) -> Result<(), ReplaceError> {
        let mut revision = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        if *revision != based_on {
            return Err(ReplaceError::Stale);
        }
        write_configured(&self.root, &policy).map_err(ReplaceError::Save)?;
        self.cell.set(policy);
        *revision += 1;
        Ok(())
    }

    /// List `host` from a card's "Always allow"; the Ask mode becomes Listed so the entry takes
    /// effect at once (`FetchPolicy::with_host`).
    pub fn allow_host(&self, host: &str) -> Result<(), String> {
        let mut revision = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let policy = self.cell.get().with_host(host)?;
        if let Err(error) = write_configured(&self.root, &policy) {
            line(&format!(
                "web fetch settings not saved: {}",
                safe(&format!("{error:#}"))
            ));
            return Err("the web fetch settings could not be saved".to_owned());
        }
        self.cell.set(policy);
        *revision += 1;
        Ok(())
    }
}

/// Read the effective solo policy, resolving each key from project, user, then default.
pub fn read_configured(root: &Path) -> anyhow::Result<FetchPolicy> {
    let mode = user_config::load_strict(root, spec(MODE_KEY)?)?;
    let mode = match mode.to_string().as_str() {
        "ask" => FetchMode::Ask,
        "listed" => FetchMode::Listed,
        "only" => FetchMode::Only,
        "always" => FetchMode::Always,
        "never" => FetchMode::Never,
        other => bail!("{MODE_KEY}: unknown web fetch mode {other:?}"),
    };
    let hosts = user_config::load_strict(root, spec(HOSTS_KEY)?)?.to_string();
    let entries = hosts
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    FetchPolicy::validated(mode, &entries).map_err(|why| anyhow!("{HOSTS_KEY}: {why}"))
}

/// Save both keys in one atomic replacement. Resolve the file again for each save in case
/// the operator moved a key. An earlier `loom config` edit yields to this save, and its later
/// edits take effect at the next start. The in-memory revision only guards browser changes.
/// A failed write leaves both keys, the applied policy and the revision unchanged.
fn write_configured(root: &Path, policy: &FetchPolicy) -> anyhow::Result<()> {
    let mode_spec = spec(MODE_KEY)?;
    let hosts_spec = spec(HOSTS_KEY)?;
    let scope = if root.join(".loom/work/config.toml").exists()
        || user_config::source_of(root, mode_spec) == Some(ConfigScope::Project)
        || user_config::source_of(root, hosts_spec) == Some(ConfigScope::Project)
    {
        ConfigScope::Project
    } else {
        ConfigScope::User
    };
    let mode = ConfigValue::Text(
        match policy.mode {
            FetchMode::Ask => "ask",
            FetchMode::Listed => "listed",
            FetchMode::Only => "only",
            FetchMode::Always => "always",
            FetchMode::Never => "never",
        }
        .to_owned(),
    );
    // An empty string clears the key. Keep an explicit empty list to shadow any user hosts.
    // Both read_configured here and hosted/check.rs must trim and discard blank entries
    // so the single space below round-trips as an empty list.
    let hosts = ConfigValue::Text(if policy.domains.is_empty() {
        " ".to_owned()
    } else {
        policy.domains.join(",")
    });
    user_config::set_scoped_all(root, scope, &[(mode_spec, &mode), (hosts_spec, &hosts)])
}

/// The installed settings, initialized by chat before the bridge exists.
pub fn settings(ctx: &PlanContext) -> Arc<WebFetchSettings> {
    ctx.services().web_fetch_or_init(|| {
        let policy = if let Some(hosted) = ctx.hosted() {
            hosted.config.web_fetch.clone()
        } else {
            read_configured(ctx.root()).unwrap_or_else(|error| {
                // The CLI validates before launch. A file can still change before install.
                line(&format!(
                    "web fetches disabled: {}",
                    safe(&format!("{error:#}"))
                ));
                FetchPolicy {
                    mode: FetchMode::Never,
                    domains: Vec::new(),
                }
            })
        };
        Arc::new(WebFetchSettings::load(ctx.root(), policy))
    })
}

/// The cell the bridge reads at each `WebFetch` request.
pub fn policy(ctx: &PlanContext) -> FetchPolicyCell {
    settings(ctx).cell.clone()
}
