//! What a probe puts on disk and starts: the private directory, the lock, one run's own
//! directory and its supervisor.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{bail, ensure, Context, Result};
use chrono::Utc;
use serde_json::Value;

use super::{is_released, PROBE_STAGE};
use crate::fs::safe_fs::{safe_create_dir_all_in_workdir, safe_open_dirfd};
use crate::fs::safe_replace::replace_private;
use crate::host_verify::runner::{installed_binary, is_session_variable};
use crate::native_worker::ids::{mint_invocation_id, validate_invocation_id, INTERRUPT_GRACE_SECS};
use crate::native_worker::index;
use crate::native_worker::machine::{HANDOFF_TURN_SECS, STARTUP_DEADLINE_SECS};
use crate::native_worker::model::{CancelRequest, NativeManifest, Provider};
use crate::native_worker::store;
use crate::native_worker::store_io::read_json;
use crate::process::{verify_process_identity, IdentityStatus, ProcessIdentity};
use crate::user_config::loom_user_dir;

const PROBE_DEADLINE_SECS: u64 = 600;
/// What the supervisor gets past its own clocks to settle the run by itself.
const SETTLE_SECS: u64 = 120;
const CANCEL_SECS: u64 = 60;
const POLL: Duration = Duration::from_millis(200);
/// Every clock the supervisor may run through before it settles the run by itself
/// (startup, the deadline, the interrupt's grace, the hand-off turn and its grace),
/// then [`SETTLE_SECS`] for teardown and the proof that the processes are gone.
pub(super) const SUPERVISE_WAIT_SECS: u64 = STARTUP_DEADLINE_SECS
    + PROBE_DEADLINE_SECS
    + 2 * INTERRUPT_GRACE_SECS
    + HANDOFF_TURN_SECS
    + SETTLE_SECS;

const PROBE_BRIEF: &str = "\
This is a probe of subagent support. Do not write, create or delete any file.
Start two subagents of your own at the same time. Ask the first to list the files in the
current directory and report how many there are. Ask the second to report the name of the
current directory and, if it can start a subagent of its own, to have that one report the
number of characters in that name. Wait for both answers, then reply in one line with the
count and the name.
";

/// `<loom user dir>/native-probes`, created private to the user.
pub(super) fn probes_dir() -> Result<PathBuf> {
    let user_dir = loom_user_dir()?;
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&user_dir)
        .with_context(|| format!("cannot create {}", user_dir.display()))?;
    let user_dir = user_dir.canonicalize()?;
    let fd = safe_open_dirfd(&user_dir)?;
    safe_create_dir_all_in_workdir(fd.as_raw_fd(), Path::new("native-probes"), 0o700)?;
    Ok(user_dir.join("native-probes"))
}

/// The provider's probe lock, held until the file is dropped; `None` while another
/// open file holds it. It ends with its process, so none is ever stale.
pub(super) fn lock(probes: &Path, provider: Provider) -> Result<Option<File>> {
    let path = probes.join(format!("{provider}.lock"));
    let file = private_file(OpenOptions::new().truncate(false), &path)?;
    match fs2::FileExt::try_lock_exclusive(&file) {
        Ok(()) => Ok(Some(file)),
        Err(error) if error.kind() == fs2::lock_contended_error().kind() => Ok(None),
        Err(error) => Err(error).with_context(|| format!("cannot lock {}", path.display())),
    }
}

pub(super) fn open_log(path: &Path) -> Result<File> {
    private_file(OpenOptions::new().truncate(true), path)
}

fn private_file(options: &mut OpenOptions, path: &Path) -> Result<File> {
    options
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
        .with_context(|| format!("cannot open {}", path.display()))
}

/// A loom process of its own session that writes to `log`, runs in `probes` (never in a
/// project) and inherits no session variable, as the daemon's supervisors do.
pub(super) fn loom_command(probes: &Path, log: File) -> Result<Command> {
    let program = installed_binary(std::env::current_exe().context("cannot locate loom")?);
    let mut command = Command::new(program);
    command
        .current_dir(probes)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    for (key, _) in std::env::vars_os() {
        if key.to_str().is_some_and(is_session_variable) {
            command.env_remove(&key);
        }
    }
    // SAFETY: the closure runs in the forked child before exec and calls only
    // setsid(2), which is async-signal-safe; it allocates nothing.
    unsafe {
        command.pre_exec(|| {
            nix::unistd::setsid()
                .map(|_| ())
                .map_err(std::io::Error::from)
        });
    }
    Ok(command)
}

fn run_prefix(provider: Provider) -> String {
    format!("run-{provider}-")
}

fn unit_of(provider: Provider) -> String {
    format!("probe-{provider}")
}

/// Removes each run an earlier probe left whose processes are proven gone. One whose
/// supervisor still runs is an error; any other stays, as evidence.
pub(super) fn sweep(probes: &Path, provider: Provider) -> Result<()> {
    let prefix = run_prefix(provider);
    for entry in fs::read_dir(probes)? {
        let entry = entry?;
        let name = entry.file_name();
        let id = name.to_str().and_then(|name| name.strip_prefix(&prefix));
        let Some(id) = id.filter(|id| validate_invocation_id(id).is_ok()) else {
            continue;
        };
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let work = entry.path().join("work");
        let state = index::invocation_state(&work, PROBE_STAGE, id);
        if matches!(&state, Ok(Some(state)) if is_released(state)) {
            remove_run(&entry.path());
            continue;
        }
        let dir = store::invocation_dir(&work, PROBE_STAGE, id);
        if let Some(pid) = running_supervisor(&dir) {
            bail!("an earlier probe of {provider} has not ended (supervisor pid {pid})");
        }
    }
    Ok(())
}

/// The supervisor `dir` names, unless it is proven gone.
fn running_supervisor(dir: &Path) -> Option<u32> {
    let claim: Value = read_json(dir, "supervisor.json").ok().flatten()?;
    let pid = u32::try_from(claim["pid"].as_u64()?).ok()?;
    if pid == 0 {
        return None;
    }
    let start_time = claim["start"].as_str().and_then(|start| start.parse().ok());
    let status = verify_process_identity(ProcessIdentity { pid, start_time });
    (status != IdentityStatus::Dead).then_some(pid)
}

/// What cannot be removed now is tried again by the next probe's sweep.
pub(super) fn remove_run(root: &Path) {
    if let Err(error) = fs::remove_dir_all(root) {
        tracing::warn!(root = %root.display(), %error, "probe run directory not removed");
    }
}

/// One probe run's own directory: `work/` holds its record, the worker runs in
/// `scratch/`, and the supervisor's build cache goes to `cache/`.
pub(super) struct Run {
    provider: Provider,
    pub(super) root: PathBuf,
    /// The invocation's record directory.
    pub(super) dir: PathBuf,
}

impl Run {
    pub(super) fn create(probes: &Path, provider: Provider) -> Result<Self> {
        let invocation_id = mint_invocation_id()?;
        let root = probes.join(format!("{}{invocation_id}", run_prefix(provider)));
        for name in ["", "work", "scratch", "cache"] {
            let dir = root.join(name);
            DirBuilder::new()
                .mode(0o700)
                .create(&dir)
                .with_context(|| format!("cannot create {}", dir.display()))?;
        }
        // One file, so that the first subagent has something to list.
        replace_private(&root, Path::new("scratch/README.txt"), b"probe\n")?;
        let manifest = manifest_of(provider, invocation_id, root.join("scratch"));
        let dir = store::create_invocation(&root.join("work"), &manifest, PROBE_BRIEF.as_bytes())?;
        Ok(Self {
            provider,
            root,
            dir,
        })
    }

    pub(super) fn work(&self) -> PathBuf {
        self.root.join("work")
    }

    pub(super) fn unit(&self) -> String {
        unit_of(self.provider)
    }

    /// Runs the supervisor to its end. It is never killed: only its own teardown proves
    /// that the worker's processes are gone.
    pub(super) fn supervise(&self, probes: &Path) -> Result<()> {
        let log = open_log(&self.root.join("supervisor.log"))?;
        let spawned = loom_command(probes, log)?
            .args(["subagents", "supervise", "--dir"])
            .arg(&self.dir)
            .env("LOOM_WORK_DIR", self.work())
            .env("XDG_CACHE_HOME", self.root.join("cache"))
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(error) => {
                // No process ever ran in it, and nothing would settle its record.
                remove_run(&self.root);
                return Err(error).context("cannot start the probe's supervisor");
            }
        };
        if ended_within(&mut child, SUPERVISE_WAIT_SECS)? {
            return Ok(());
        }
        let request = CancelRequest {
            reason: "the probe's deadline passed".to_owned(),
            requested_at: Utc::now(),
            by: "probe".to_owned(),
        };
        store::write_cancel(&self.dir, &request)?;
        ensure!(
            ended_within(&mut child, CANCEL_SECS)?,
            "the probe's supervisor (pid {}) did not end",
            child.id()
        );
        Ok(())
    }
}

/// The run's manifest: the provider's floor lane, with subagents on.
fn manifest_of(provider: Provider, invocation_id: String, scratch: PathBuf) -> NativeManifest {
    let model = match provider {
        Provider::Codex => crate::codex::CODEX_IMPLEMENTER_MODEL_TERRA,
        Provider::Agy => crate::agy::AGY_MODEL_HELIUM,
    };
    NativeManifest {
        v: 1,
        stage_id: PROBE_STAGE.to_owned(),
        unit_id: unit_of(provider),
        invocation_id,
        owner_session_id: "probe".to_owned(),
        workspace_root: scratch,
        brief_path: PathBuf::from("brief.md"),
        brief_sha256: crate::utils::sha256_hex(PROBE_BRIEF.as_bytes()),
        model: model.to_owned(),
        effort: "high".to_owned(),
        deadline_secs: PROBE_DEADLINE_SECS,
        created_at: Utc::now(),
        provider,
        subagents: true,
        subagents_off: None,
    }
}

fn ended_within(child: &mut Child, secs: u64) -> Result<bool> {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while child.try_wait()?.is_none() {
        if Instant::now() >= deadline {
            return Ok(false);
        }
        std::thread::sleep(POLL);
    }
    Ok(true)
}
