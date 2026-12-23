//! NS3: the probe the daemon starts by itself, once per provider and program version.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, TimeDelta, Utc};

use super::run::{lock, loom_command, open_log, probes_dir};
use super::scrub::scrub_text;
use super::RECORD_VERSION;
use crate::agy::find_agy_path;
use crate::native_worker::model::Provider;
use crate::native_worker::subagent_gate::{
    installed_version, load_record, save_record, ProbeRecord, ProbeVerdict,
};

/// How long after a run without an answer the daemon tries again.
const PROBE_RETRY_SECS: i64 = 21_600;
/// The shortest time between two checks of one provider in this process.
const CHECK_INTERVAL: Duration = Duration::from_secs(60);
/// An update every agy loom works with sends: its name proves that the file read is
/// the program itself.
const CHUNK_UPDATE: &[u8] = b"agent_message_chunk";
const SUBAGENT_UPDATE: &[u8] = b"subagent_update";
pub(super) const READ_BYTES: usize = 64 * 1024;

/// When this process last started a check of each provider.
static CHECKED: LazyLock<Mutex<HashMap<Provider, Instant>>> = LazyLock::new(Mutex::default);

/// NS3: starts one background probe of `provider` when the installed version of its
/// program has no verdict yet; returns at once. Every error is logged and starts nothing.
pub fn ensure_probed(provider: Provider) {
    // A unit test must never start a provider or read the operator's records.
    if cfg!(test) || !claim_check(provider) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name(format!("probe-{provider}"))
        .spawn(move || {
            let checked = check(
                provider,
                Utc::now(),
                || installed_version(provider),
                || reports_subagents(provider),
                || launch(provider),
            );
            if let Err(error) = checked {
                tracing::warn!(%provider, error = %format!("{error:#}"), "subagent probe not started");
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%provider, %error, "subagent probe check not started");
    }
}

fn claim_check(provider: Provider) -> bool {
    let mut checked = CHECKED.lock().unwrap_or_else(PoisonError::into_inner);
    let recent = checked
        .get(&provider)
        .is_some_and(|at| at.elapsed() < CHECK_INTERVAL);
    if !recent {
        checked.insert(provider, Instant::now());
    }
    !recent
}

/// One pass of the schedule. `launch` runs a whole probe and returns when it ended.
pub(super) fn check(
    provider: Provider,
    now: DateTime<Utc>,
    installed: impl Fn() -> Result<String, String>,
    reports: impl Fn() -> Result<bool>,
    launch: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let version = installed().map_err(|error| anyhow!(error))?;
    if !probe_due(load_record(provider)?.as_ref(), &version, now) {
        return Ok(());
    }
    if !reports()? {
        let reason = format!("this {provider} version has no subagent reporting");
        let answer = (ProbeVerdict::Fail, reason);
        return save_if_due(provider, &version, now, &installed, answer);
    }
    let probes = probes_dir()?;
    // Read again under the lock: a probe may have ended since the read above.
    let still_due = match lock(&probes, provider)? {
        Some(_held) => probe_due(load_record(provider)?.as_ref(), &version, now),
        None => false,
    };
    if !still_due {
        return Ok(());
    }
    if let Err(error) = launch() {
        // Recorded, so that the retry waits as long as after a run without an answer.
        let reason = scrub_text(&format!("the probe could not start: {error:#}"));
        let answer = (ProbeVerdict::NotRun, reason);
        save_if_due(provider, &version, now, &installed, answer)
            .map_err(|unsaved| unsaved.context(format!("the probe could not start: {error:#}")))?;
        return Err(error);
    }
    let answered = load_record(provider)?
        .is_some_and(|record| record.program_version == version && record.probed_at >= now);
    if answered {
        return Ok(());
    }
    // Relative to loom's home: the reason reaches status surfaces and unit manifests.
    let log = log_name(provider);
    let reason = format!("the probe could not run; see native-probes/{log}");
    let answer = (ProbeVerdict::NotRun, reason);
    save_if_due(provider, &version, now, &installed, answer)
}

/// Whether the daemon probes `version`: a `Pass` or `Fail` of it is final, a run
/// without an answer is repeated 6 hours after it.
pub(super) fn probe_due(record: Option<&ProbeRecord>, version: &str, now: DateTime<Utc>) -> bool {
    let Some(record) = record.filter(|record| record.program_version == version) else {
        return true;
    };
    record.verdict == ProbeVerdict::NotRun
        && now.signed_duration_since(record.probed_at) >= TimeDelta::seconds(PROBE_RETRY_SECS)
}

/// Saves a record no worker run stands behind, unless another probe runs (it writes
/// its own) or has answered since, or `version` is no longer the installed one: the
/// verdict of the installed version stays.
fn save_if_due(
    provider: Provider,
    version: &str,
    now: DateTime<Utc>,
    installed: &impl Fn() -> Result<String, String>,
    (verdict, reason): (ProbeVerdict, String),
) -> Result<()> {
    let Some(_held) = lock(&probes_dir()?, provider)? else {
        return Ok(());
    };
    if !probe_due(load_record(provider)?.as_ref(), version, now) {
        return Ok(());
    }
    if installed().map_err(|error| anyhow!(error))? != version {
        return Ok(());
    }
    save_record(&ProbeRecord {
        v: RECORD_VERSION,
        provider,
        program_version: version.to_owned(),
        loom_version: env!("CARGO_PKG_VERSION").to_owned(),
        probed_at: now,
        verdict,
        reasons: vec![reason],
        children: Vec::new(),
        capture: None,
    })
}

fn log_name(provider: Provider) -> String {
    format!("{provider}-probe.log")
}

/// Runs `loom subagents probe` in a process of its own, which outlives this daemon and
/// ends by its own deadline.
fn launch(provider: Provider) -> Result<()> {
    let probes = probes_dir()?;
    let log = open_log(&probes.join(log_name(provider)))?;
    let mut command = loom_command(&probes, log)?;
    command.args(["subagents", "probe", "--provider", provider.as_str()]);
    let mut child = command.spawn().context("cannot start the probe")?;
    let status = child.wait().context("cannot wait for the probe")?;
    tracing::info!(%provider, %status, "subagent probe ended");
    Ok(())
}

/// Whether the installed program can report a subagent at all. The protocol has no answer
/// that says so, but an agy that lacks the update's name cannot send the update.
fn reports_subagents(provider: Provider) -> Result<bool> {
    match provider {
        Provider::Codex => Ok(true),
        Provider::Agy => {
            let program = find_agy_path()?.canonicalize()?;
            let file =
                File::open(&program).with_context(|| format!("open {}", program.display()))?;
            holds_subagent_reporting(file).with_context(|| format!("read {}", program.display()))
        }
    }
}

/// `false` only for a program that holds [`CHUNK_UPDATE`] and lacks [`SUBAGENT_UPDATE`].
/// One that holds neither (a wrapper script, a packed program) says nothing, so the
/// probe finds out.
pub(super) fn holds_subagent_reporting(mut program: impl Read) -> std::io::Result<bool> {
    let overlap = CHUNK_UPDATE.len().max(SUBAGENT_UPDATE.len()) - 1;
    let mut buffer = Vec::with_capacity(READ_BYTES + overlap);
    let mut is_agy = false;
    loop {
        let limit = READ_BYTES as u64;
        if program.by_ref().take(limit).read_to_end(&mut buffer)? == 0 {
            return Ok(!is_agy);
        }
        if holds(&buffer, SUBAGENT_UPDATE) {
            return Ok(true);
        }
        is_agy = is_agy || holds(&buffer, CHUNK_UPDATE);
        buffer.drain(..buffer.len().saturating_sub(overlap));
    }
}

fn holds(bytes: &[u8], name: &[u8]) -> bool {
    bytes.windows(name.len()).any(|window| window == name)
}
