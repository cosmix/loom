//! Supervisor process for one native worker: boundary, protocol loop, teardown and settlement.
#[cfg(test)]
mod agy_contract_tests;
#[cfg(test)]
mod agy_tests;
mod claim;
pub mod control;
mod driver;
mod io;
#[cfg(all(test, target_os = "macos"))]
pub(crate) mod lifecycle_tests;
mod preflight;
mod session;
#[cfg(test)]
mod startup_tests;
mod teardown;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_io;
#[cfg(test)]
mod tests_stage_cache;

use std::path::{Path, PathBuf};
use std::process::{ChildStderr, ChildStdin, ChildStdout, ExitCode};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};

pub use io::SystemClock;
pub(crate) use io::CAPPED_MARKER;
pub use teardown::settle;
pub(crate) use teardown::{prove_and_reclaim, unprovable_spawn};
pub(crate) use teardown::{retire_recorded, stop_unrecorded};

use self::claim::{admitted_manifest, claim, invocation_of, stage_cache_of};
use self::io::{start_pipes, IoThreads};
use self::session::Session;
use self::teardown::{settle_exit, settle_unspawned};
use super::boundary::{self, BoundarySpec, ProviderLaunch, Quiescence, SpawnedBoundary};
use super::model::{
    BoundaryIdentity, NativeEvent, NativeManifest, Outcome, Provider, REAP_GRACE_SECS,
};
use super::protocol::frame::Transport;
use super::protocol::wire::SandboxMode;
use super::proxy;
use super::store::{self, EventLog};
use crate::agy::home::RunHome;
use crate::stage_cache::StageCache;

/// Time source of the loop; tests step it.
pub trait Clock {
    fn now(&self) -> Instant;
}

/// Drives the reducer over `transport` until it tears down; returns the
/// teardown's outcome and reason. Any record failure is an `Err`. `mode` is
/// the boundary mode the launch confirmed (`SpawnedBoundary::activate`); a
/// Codex manifest's `thread/start` and `turn/start` carry it, an agy manifest
/// ignores it.
pub fn run_session<T: Transport>(
    dir: &Path,
    transport: &mut T,
    clock: &dyn Clock,
    mode: SandboxMode,
) -> Result<(Outcome, String)> {
    Session::new(dir, transport, clock, mode)?.run()
}

/// The provider half of the launch: what preflight resolved.
enum Tools {
    Codex {
        codex_home: PathBuf,
        codex_program: PathBuf,
    },
    Agy {
        agy_program: PathBuf,
    },
}

/// The provider's preflight: its tools and the loom executable.
fn preflight_for(manifest: &NativeManifest) -> Result<(Tools, PathBuf), String> {
    match manifest.provider {
        Provider::Codex => {
            preflight::preflight(manifest).map(|(codex_home, codex_program, loom)| {
                let tools = Tools::Codex {
                    codex_home,
                    codex_program,
                };
                (tools, loom)
            })
        }
        Provider::Agy => preflight::agy_preflight(manifest)
            .map(|(agy_program, loom)| (Tools::Agy { agy_program }, loom)),
    }
}

/// Settles the run home with the teardown's verdict: `Released` removes the
/// run directory, then its lease (true); `Unverified` keeps both for
/// `sweep_run_homes` (false). No run home (a Codex record) is false.
pub(crate) fn finish_run_home(home: Option<RunHome>, quiescence: Quiescence) -> Result<bool> {
    match home {
        Some(home) => home.finish(&quiescence),
        None => Ok(false),
    }
}

/// [`finish_run_home`] whose error is printed: it never changes the outcome.
fn finish_or_report(home: Option<RunHome>, quiescence: Quiescence) {
    if let Err(e) = finish_run_home(home, quiescence) {
        eprintln!("agy run home was not removed: {e:#}");
    }
}

/// Removes the run home of a run that never reached the spawn; the error is printed.
fn discard_run_home(home: Option<RunHome>) {
    if let Some(Err(e)) = home.map(RunHome::remove) {
        eprintln!("agy run home was not removed: {e:#}");
    }
}

/// Runs the invocation in `dir` from admission to settlement.
///
/// `Ok(SUCCESS)` once settled (or when the record was already terminal),
/// `Ok(1)` when settling could not append, `Err` for a refusal.
pub fn run_from_dir(dir: &Path) -> Result<ExitCode> {
    claim(dir)?;
    let Some(manifest) = admitted_manifest(dir)? else {
        return Ok(ExitCode::SUCCESS);
    };
    let invocation = match invocation_of(dir) {
        Ok(invocation) => invocation,
        Err(e) => return Ok(settle_unspawned(dir, &format!("{e:#}"))),
    };
    let (tools, loom_program) = match preflight_for(&manifest) {
        Ok(tools) => tools,
        Err(reason) => return Ok(settle_unspawned(dir, &reason)),
    };
    let socket_dir = match proxy::socket_dir() {
        Ok(socket_dir) => socket_dir,
        Err(e) => return Ok(settle_unspawned(dir, &format!("socket directory: {e}"))),
    };
    let proxy_socket = socket_dir.path().join(proxy::SOCKET_NAME);
    let proxy = match proxy::start(&proxy_socket, proxy_domains(manifest.provider)) {
        Ok(proxy) => proxy,
        Err(e) => return Ok(settle_unspawned(dir, &format!("proxy start failed: {e:#}"))),
    };
    let stage_cache = match stage_cache_of(dir, &manifest.stage_id) {
        Ok(cache) => cache,
        Err(e) => return Ok(settle_unspawned(dir, &format!("stage cache: {e:#}"))),
    };
    let provider = manifest.provider;
    let shared = Shared {
        proxy_socket,
        loom_program,
        stage_cache,
        invocation,
    };
    let (spec, run_home) = match launch_spec(manifest, tools, shared) {
        Ok(launch) => launch,
        Err(reason) => return Ok(settle_unspawned(dir, &reason)),
    };
    let code = spawn_and_supervise(dir, &spec, provider, run_home);
    drop((proxy, socket_dir)); // in order: the proxy stops before its directory goes
    Ok(code)
}

/// The proxy allowlist of `provider`'s boundary.
fn proxy_domains(provider: Provider) -> &'static [&'static str] {
    match provider {
        Provider::Codex => &crate::codex::CODEX_SANDBOX_DOMAINS,
        Provider::Agy => &crate::agy::AGY_SANDBOX_DOMAINS,
    }
}

/// What every provider's boundary gets alike.
struct Shared {
    proxy_socket: PathBuf,
    loom_program: PathBuf,
    stage_cache: StageCache,
    invocation: String,
}

/// The boundary spec of `manifest`'s provider, and for agy the private run
/// home it binds (created here, last before the spawn, so no earlier exit
/// leaves one behind).
fn launch_spec(
    manifest: NativeManifest,
    tools: Tools,
    shared: Shared,
) -> Result<(BoundarySpec, Option<RunHome>), String> {
    let Shared {
        proxy_socket,
        loom_program,
        stage_cache,
        invocation,
    } = shared;
    match tools {
        Tools::Codex {
            codex_home,
            codex_program,
        } => {
            let spec = BoundarySpec {
                worktree: manifest.workspace_root,
                launch: ProviderLaunch::codex(codex_home, codex_program, manifest.subagents),
                proxy_socket,
                loom_program,
                stage_cache: Some(stage_cache),
                invocation,
            };
            Ok((spec, None))
        }
        Tools::Agy { agy_program } => {
            let home = preflight::agy_run_home(&manifest)?;
            let spec = BoundarySpec {
                worktree: manifest.workspace_root,
                launch: crate::agy::launch::worker_launch(agy_program, &home),
                proxy_socket,
                loom_program,
                stage_cache: Some(stage_cache),
                invocation,
            };
            Ok((spec, Some(home)))
        }
    }
}

/// Marks the spawn, spawns the boundary from this (main) thread, before any
/// reader, writer or drain thread exists, and supervises it to settlement.
fn spawn_and_supervise(
    dir: &Path,
    spec: &BoundarySpec,
    provider: Provider,
    run_home: Option<RunHome>,
) -> ExitCode {
    // Durable before a boundary process can exist: a crash between the spawn
    // and `boundary.json` must not let the daemon release ownership unproven.
    if let Err(e) = store::mark_spawn_begun(dir) {
        discard_run_home(run_home);
        return settle_unspawned(dir, &format!("spawn marker: {e}"));
    }
    if let Some(Err(e)) = run_home.as_ref().map(RunHome::mark_spawn_begun) {
        discard_run_home(run_home);
        return settle_unspawned(dir, &format!("agy run home spawn marker: {e:#}"));
    }
    match boundary::spawn(spec) {
        Ok(spawned) => supervise_boundary(dir, spawned, provider, run_home),
        Err(e) => {
            let started = boundary::spawn_started(&e);
            if started {
                // Its lease names a spawn without an identity: the sweep keeps
                // the run home until a reboot proves the boundary gone.
                drop(run_home);
            } else {
                finish_or_report(run_home, Quiescence::Released);
            }
            teardown::settle_spawn_failure(dir, &format!("{e:#}"), started)
        }
    }
}

/// Records the boundary, activates it, runs the session, tears the boundary
/// down and settles. Only the pipes move out of `spawned`; the rest (the
/// process, the mounted Cargo home on Linux, the control channel and reserved
/// port on macOS) lives until this function returns, after the boundary is
/// retired. A boundary not proven empty keeps its scratch and its agy run home
/// on disk.
fn supervise_boundary(
    dir: &Path,
    mut spawned: SpawnedBoundary,
    provider: Provider,
    run_home: Option<RunHome>,
) -> ExitCode {
    let identity = match boundary::identity_for(&spawned) {
        Ok(identity) => identity,
        Err(e) if run_home.is_none() => return teardown::settle_unrecorded(dir, spawned, &e),
        Err(e) => return settle_unrecorded_run(dir, spawned, run_home, &e),
    };
    // The provider starts only once `boundary.json` names the boundary; an
    // activation error means it never started and the protocol must not.
    let started = match record_boundary(dir, &identity, run_home.as_ref()) {
        Ok(()) => spawned.activate().map_err(|e| {
            let reason = format!("boundary activation failed: {e:#}");
            (Outcome::Failed, reason)
        }),
        Err(e) => Err((
            Outcome::Unknown,
            format!("could not record boundary: {e:#}"),
        )),
    };
    let (stdin, stdout, stderr) = (spawned.stdin, spawned.stdout, spawned.stderr);
    let (result, threads) = match started {
        Ok(mode) => run_pipes(dir, (stdin, stdout, stderr), provider, mode),
        Err(settled) => {
            drop((stdin, stdout, stderr));
            (Ok(settled), None)
        }
    };
    let quiescence = teardown::retire_recorded(&mut spawned.process, &identity);
    #[cfg(target_os = "linux")]
    boundary::keep_scratch_unless_released(&mut spawned.scratch, &quiescence);
    if let Err(e) = finish_run_home(run_home, quiescence.clone()) {
        eprintln!("agy run home was not removed: {e:#}");
    }
    if let (Quiescence::Released, Some(threads)) = (&quiescence, threads) {
        threads.join_within(Duration::from_secs(REAP_GRACE_SECS));
    }
    let (outcome, reason) = result.unwrap_or_else(|e| {
        (
            Outcome::Unknown,
            format!("event log or record failure: {e:#}"),
        )
    });
    settle_exit(dir, outcome, &reason, quiescence)
}

/// `teardown::settle_unrecorded` for a run with an agy run home: the home goes
/// only when stopping the unrecorded boundary proved it released.
fn settle_unrecorded_run(
    dir: &Path,
    spawned: SpawnedBoundary,
    run_home: Option<RunHome>,
    error: &anyhow::Error,
) -> ExitCode {
    let quiescence = teardown::stop_unrecorded(spawned);
    finish_or_report(run_home, quiescence.clone());
    let quiescence = match quiescence {
        Quiescence::Unverified(detail) => {
            Quiescence::Unverified(format!("no boundary identity ({error:#}): {detail}"))
        }
        released => released,
    };
    let reason = format!("could not record boundary: {error:#}");
    settle_exit(dir, Outcome::Unknown, &reason, quiescence)
}

type Pipes = (ChildStdin, ChildStdout, ChildStderr);

/// Runs the session over the boundary's pipes; the threads come back still
/// running, for a bounded join once the boundary is proven empty.
fn run_pipes(
    dir: &Path,
    (stdin, stdout, stderr): Pipes,
    provider: Provider,
    mode: SandboxMode,
) -> (Result<(Outcome, String)>, Option<IoThreads>) {
    match start_pipes(dir, stdin, stdout, stderr, provider.as_str()) {
        Ok(mut transport) => {
            let result = run_session(dir, &mut transport, &SystemClock, mode);
            (result, Some(transport.close_input()))
        }
        Err(e) => (Err(anyhow!(e).context("start the pipe threads")), None),
    }
}

/// `boundary.json` first, so a crash after this point leaves a findable boundary.
/// Codex's own sandbox always runs on Linux: qualification requires it to nest.
/// An agy run home's lease records the identity too, for `sweep_run_homes`.
fn record_boundary(
    dir: &Path,
    identity: &BoundaryIdentity,
    run_home: Option<&RunHome>,
) -> Result<()> {
    store::write_boundary(dir, identity)?;
    if let Some(home) = run_home {
        home.record_boundary(identity)?;
    }
    EventLog::open(dir)?.append(NativeEvent::BoundaryCreated)?;
    Ok(())
}
