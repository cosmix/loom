//! The real confined agy process: the start sequence on the owner thread and
//! the teardown the owner runs through [`Confined::retire`].

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use tempfile::TempDir;

use super::super::home::RunHome;
use super::owner::{Confined, ConfinedIo};
use super::stop::PrintStop;
use crate::native_worker::boundary::{
    self, BoundarySpec, ProviderLaunch, Quiescence, SpawnedBoundary,
};
use crate::native_worker::ids::mint_invocation_id;
use crate::native_worker::model::BoundaryIdentity;
use crate::native_worker::proxy::{self, ProxyHandle};
use crate::native_worker::supervisor;
use crate::process::OwnedProcess;

/// What one run launches, built once the run home exists.
pub(super) struct Plan {
    pub worktree: PathBuf,
    pub launch: ProviderLaunch,
    /// Kept alive until teardown: a temporary worktree.
    pub held: Option<TempDir>,
}

pub(super) type MakePlan = Box<dyn FnOnce(&RunHome) -> Result<Plan> + Send>;

/// Everything created before the boundary spawns. The proxy is declared before
/// its socket directory, so it drops first.
struct Prepared {
    spec: BoundarySpec,
    proxy: ProxyHandle,
    socket_dir: TempDir,
    held: Option<TempDir>,
}

/// Steps 8 to 14 of a start, on the owner thread (the owner has already
/// refused to call this once a stop was set). `Ok(None)`: a stop came while the
/// run was prepared, and nothing is left behind.
pub(super) fn start_boundary(
    stop: &PrintStop,
    login_home: &Path,
    make: MakePlan,
) -> Result<Option<Box<dyn Confined>>> {
    let id = mint_invocation_id().context("mint the agy run id")?;
    let run = RunHome::create(login_home, &id, None)?;
    let prepared = match prepare(&run, &id, make) {
        Ok(prepared) => prepared,
        Err(error) => {
            discard(run);
            return Err(error);
        }
    };
    if stop.is_stopped() {
        discard(run);
        return Ok(None);
    }
    spawn_confined(run, prepared).map(Some)
}

fn prepare(run: &RunHome, id: &str, make: MakePlan) -> Result<Prepared> {
    let socket_dir = proxy::socket_dir().context("proxy socket directory")?;
    let proxy_socket = socket_dir.path().join(proxy::SOCKET_NAME);
    let proxy = proxy::start(&proxy_socket, &crate::agy::AGY_SANDBOX_DOMAINS)
        .context("proxy start failed")?;
    let Plan {
        worktree,
        launch,
        held,
    } = make(run)?;
    let spec = BoundarySpec {
        worktree,
        launch,
        proxy_socket,
        loom_program: boundary::loom_program::current().context("the loom executable path")?,
        stage_cache: None,
        invocation: id.to_owned(),
    };
    Ok(Prepared {
        spec,
        proxy,
        socket_dir,
        held,
    })
}

/// Spawns the boundary, records its identity and activates it. Every error
/// leaves the boundary retired and the run home settled as far as it can be
/// proven.
fn spawn_confined(run: RunHome, prepared: Prepared) -> Result<Box<dyn Confined>> {
    let (run, spawned, identity) = spawn_recorded(run, &prepared.spec)?;
    let group = spawned.boundary_pid;
    let Prepared {
        proxy,
        socket_dir,
        held,
        ..
    } = prepared;
    Ok(Box::new(BoundaryRun {
        io: Some(ConfinedIo {
            stdin: Some(Box::new(spawned.stdin)),
            stdout: Box::new(spawned.stdout),
            stderr: Box::new(spawned.stderr),
        }),
        process: spawned.process,
        identity,
        group,
        #[cfg(target_os = "linux")]
        scratch: spawned.scratch,
        #[cfg(target_os = "macos")]
        _mac: Box::new(spawned.mac),
        run: Some(run),
        proxy: Some(proxy),
        socket_dir: Some(socket_dir),
        _held: held,
    }))
}

/// The spawn itself, from the lease's spawn marker to an activated boundary
/// whose identity the lease holds.
fn spawn_recorded(
    run: RunHome,
    spec: &BoundarySpec,
) -> Result<(RunHome, SpawnedBoundary, BoundaryIdentity)> {
    if let Err(error) = run.mark_spawn_begun() {
        discard(run);
        return Err(error);
    }
    let mut spawned = match boundary::spawn(spec) {
        Ok(spawned) => spawned,
        Err(error) => {
            if boundary::spawn_started(&error) {
                // Its lease names a spawn without an identity: the sweep keeps
                // the directory until a reboot proves the boundary gone.
                drop(run);
            } else {
                finish_run(run, &Quiescence::Released);
            }
            return Err(error);
        }
    };
    let identity = match boundary::identity_for(&spawned) {
        Ok(identity) => identity,
        Err(error) => {
            let quiescence = supervisor::stop_unrecorded(spawned);
            finish_run(run, &quiescence);
            return Err(error);
        }
    };
    let group = spawned.boundary_pid;
    let activated = run
        .record_boundary(&identity)
        .and_then(|()| spawned.activate().map(drop));
    if let Err(error) = activated {
        let quiescence = retire_process(&mut spawned.process, &identity, group, true);
        #[cfg(target_os = "linux")]
        boundary::keep_scratch_unless_released(&mut spawned.scratch, &quiescence);
        finish_run(run, &quiescence);
        return Err(error);
    }
    Ok((run, spawned, identity))
}

/// A run home whose boundary never spawned.
fn discard(run: RunHome) {
    if let Err(error) = run.remove() {
        tracing::warn!("agy run home was not removed: {error:#}");
    }
}

/// Settles the run home with the teardown's verdict: it goes only on proof.
fn finish_run(run: RunHome, quiescence: &Quiescence) {
    if let Err(error) = run.finish(quiescence) {
        tracing::warn!("agy run home was not settled: {error:#}");
    }
}

/// Ends the boundary whose input the caller closed. Linux with `kill_first`
/// sends the group SIGKILL while the leader is still unreaped, so the group id
/// cannot belong to anything else. macOS skips it: `retire_recorded` runs the
/// session cleanup, which needs the unreaped leader.
fn retire_process(
    process: &mut OwnedProcess,
    identity: &BoundaryIdentity,
    group: i32,
    kill_first: bool,
) -> Quiescence {
    #[cfg(target_os = "linux")]
    if kill_first {
        crate::process::signal_group_id(group, nix::sys::signal::Signal::SIGKILL);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (group, kill_first);
    supervisor::retire_recorded(process, identity)
}

/// A started, activated boundary. The spawned boundary's other parts live here
/// until the run ends: on Linux its private Cargo home, on macOS its control
/// channel and reserved port.
struct BoundaryRun {
    io: Option<ConfinedIo>,
    process: OwnedProcess,
    identity: BoundaryIdentity,
    /// The leader's pid, which is also its group id.
    group: i32,
    #[cfg(target_os = "linux")]
    scratch: crate::os_confine::scratch::CargoScratch,
    #[cfg(target_os = "macos")]
    _mac: Box<dyn std::any::Any + Send>,
    run: Option<RunHome>,
    proxy: Option<ProxyHandle>,
    socket_dir: Option<TempDir>,
    _held: Option<TempDir>,
}

impl Confined for BoundaryRun {
    fn take_io(&mut self) -> ConfinedIo {
        // Taken once; a second call sees a closed process.
        self.io.take().unwrap_or_else(|| ConfinedIo {
            stdin: None,
            stdout: Box::new(std::io::empty()),
            stderr: Box::new(std::io::empty()),
        })
    }

    fn exited(&mut self) -> bool {
        // Never `try_wait`: it reaps the leader and frees its pid and group id.
        !matches!(self.process.wait_unreaped(Duration::ZERO), Ok(None))
    }

    fn retire(&mut self, kill_first: bool) -> Quiescence {
        let quiescence = retire_process(&mut self.process, &self.identity, self.group, kill_first);
        #[cfg(target_os = "linux")]
        boundary::keep_scratch_unless_released(&mut self.scratch, &quiescence);
        if let Some(run) = self.run.take() {
            finish_run(run, &quiescence);
        }
        // The proxy stops before its directory goes.
        drop(self.proxy.take());
        drop(self.socket_dir.take());
        quiescence
    }
}
