//! What the gate reads from and writes to the machine: the probe record under loom's
//! user directory, and the version line of the installed provider program.

use super::{ProbeRecord, ProbeVerdict};
use crate::fs::safe_read;
use crate::fs::safe_replace::replace_private;
use crate::native_worker::model::Provider;
use crate::native_worker::subagent_probe::scrub_text;
use crate::user_config::loom_user_dir;
use anyhow::{ensure, Context};
use std::collections::HashMap;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use toml_edit::DocumentMut;

/// The directory of the probe records beneath loom's user directory.
const PROBES_DIR: &str = "native-probes";
pub(in crate::native_worker) const RECORD_VERSION: u32 = 1;
const MAX_RECORD_BYTES: usize = 64 * 1024;
const VERSION_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_VERSION_BYTES: usize = 200;
/// How long a status surface repeats a version line or a failure to read one.
const STATUS_VERSION_AGE: Duration = Duration::from_secs(60);
/// How long one version answer serves the admissions that follow it. A program can
/// change between its answer and the launch in any case; without this bound, a tick
/// that admits many units waits for the program once per unit.
pub(super) const LAUNCH_VERSION_AGE: Duration = Duration::from_secs(5);

pub fn record_path(provider: Provider) -> anyhow::Result<PathBuf> {
    Ok(loom_user_dir()?.join(record_name(provider)))
}

fn record_name(provider: Provider) -> PathBuf {
    Path::new(PROBES_DIR).join(format!("{}.json", provider.as_str()))
}

/// Whether a unit test would reach the operator's own loom home: it installed no
/// user-config redirect. Always false outside the lib test binary.
fn operator_home_in_test(user_dir: &Path) -> bool {
    cfg!(test)
        && [
            dirs::home_dir().map(|home| home.join(".loom")),
            std::env::var_os("LOOM_HOME").map(PathBuf::from),
        ]
        .into_iter()
        .flatten()
        .any(|dir| dir == user_dir)
}

/// The user directory with its links resolved, as every read and write of the records
/// uses it: the safe readers refuse a root that is itself a link.
pub(in crate::native_worker) fn resolved(user_dir: PathBuf) -> PathBuf {
    user_dir.canonicalize().unwrap_or(user_dir)
}

/// The saved record of `provider`; a damaged one is an error, never a missing one.
pub fn load_record(provider: Provider) -> anyhow::Result<Option<ProbeRecord>> {
    let user_dir = loom_user_dir()?;
    if operator_home_in_test(&user_dir) {
        return Ok(None);
    }
    let user_dir = resolved(user_dir);
    let name = record_name(provider);
    let bytes = match safe_read::read_bounded(&user_dir, &name, MAX_RECORD_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if safe_read::is_not_found(&error) => return Ok(None),
        Err(error) => return Err(error.context(format!("reading {}", name.display()))),
    };
    let record: ProbeRecord =
        serde_json::from_slice(&bytes).with_context(|| format!("parsing {}", name.display()))?;
    ensure!(
        record.v == RECORD_VERSION,
        "{} has version {}, expected {RECORD_VERSION}",
        name.display(),
        record.v
    );
    ensure!(
        record.provider == provider,
        "{} holds a record of {}",
        name.display(),
        record.provider.as_str()
    );
    Ok(Some(record))
}

pub fn save_record(record: &ProbeRecord) -> anyhow::Result<()> {
    let user_dir = loom_user_dir()?;
    ensure!(
        !operator_home_in_test(&user_dir),
        "a unit test without a user-config redirect saves no probe record"
    );
    let dir = user_dir.join(PROBES_DIR);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .with_context(|| format!("creating {}", dir.display()))?;
    let bytes = serde_json::to_vec_pretty(record)?;
    replace_private(&resolved(user_dir), &record_name(record.provider), &bytes)
}

/// NS2 on a real unit: turns a passing record of `provider` into a failing
/// one with `reason`, so its subagents stay off until a new probe passes. Any other
/// record stays as it is.
pub fn void_record(provider: Provider, reason: &str) -> anyhow::Result<()> {
    let saved = load_record(provider)?;
    let Some(record) = saved.filter(|record| record.verdict == ProbeVerdict::Pass) else {
        return Ok(());
    };
    save_record(&ProbeRecord {
        verdict: ProbeVerdict::Fail,
        reasons: vec![reason.to_owned()],
        ..record
    })
}

/// One installed program file: a reinstall changes its length or a time. The change
/// time is there because an installer may restore the modified time.
#[derive(PartialEq, Eq, Hash)]
struct ProgramFile {
    path: PathBuf,
    len: u64,
    modified: SystemTime,
    changed: (i64, i64),
}

/// What each program file last answered, and when.
type Answers = HashMap<ProgramFile, (Instant, Result<String, String>)>;
static VERSIONS: LazyLock<Mutex<Answers>> = LazyLock::new(Mutex::default);

/// The installed program's version line, or why it cannot be read, asked now: a
/// wrapper's program changes without the wrapper's file changing, so what decides a
/// probe is never remembered.
pub fn installed_version(provider: Provider) -> Result<String, String> {
    find_and_ask(provider, Duration::ZERO)
}

/// [`installed_version`] for a launch: the units admitted together share one answer.
pub(super) fn launch_version(provider: Provider) -> Result<String, String> {
    find_and_ask(provider, LAUNCH_VERSION_AGE)
}

/// [`installed_version`] for a status surface, which may repeat an answer of the last
/// minute: a program that hangs is not started again by every publish.
pub(super) fn recent_version(provider: Provider) -> Result<String, String> {
    find_and_ask(provider, STATUS_VERSION_AGE)
}

fn find_and_ask(provider: Provider, max_age: Duration) -> Result<String, String> {
    let found = match provider {
        Provider::Codex => crate::codex::find_codex_path(),
        Provider::Agy => crate::agy::find_agy_path(),
    };
    match found {
        Ok(program) => version_of(provider, &program, max_age),
        Err(error) => Err(scrub_text(&format!("{error:#}"))),
    }
}

/// The version line of `program`: the answer it gave less than `max_age` ago, else a
/// new one. A failure is an answer too, and is scrubbed: it goes into records.
pub(super) fn version_of(
    provider: Provider,
    program: &Path,
    max_age: Duration,
) -> Result<String, String> {
    let scrubbed = |error: anyhow::Error| scrub_text(&format!("{error:#}"));
    let file = program_file(program).map_err(scrubbed)?;
    let versions = || VERSIONS.lock().unwrap_or_else(PoisonError::into_inner);
    let known = versions().get(&file).cloned();
    if let Some((_, answer)) = known.filter(|(asked, _)| asked.elapsed() < max_age) {
        return answer;
    }
    // The lock is free while the program runs: a slow one holds up no other caller.
    let answer = ask_version(provider, &file.path).map_err(scrubbed);
    versions().insert(file, (Instant::now(), answer.clone()));
    answer
}

fn program_file(found: &Path) -> anyhow::Result<ProgramFile> {
    let path = found
        .canonicalize()
        .with_context(|| format!("resolving {}", found.display()))?;
    let meta = std::fs::metadata(&path).with_context(|| format!("reading {}", path.display()))?;
    Ok(ProgramFile {
        len: meta.len(),
        modified: meta.modified()?,
        changed: (meta.ctime(), meta.ctime_nsec()),
        path,
    })
}

fn ask_version(provider: Provider, program: &Path) -> anyhow::Result<String> {
    let mut command = Command::new(program);
    command.arg("--version").stdin(Stdio::null());
    if provider == Provider::Agy {
        command.env("AGY_CLI_DISABLE_AUTO_UPDATE", "1");
    }
    let operation = format!("{} --version", provider.as_str());
    let output =
        crate::process::run_bounded_output(&mut command, VERSION_TIMEOUT, operation.as_str())?;
    ensure!(
        output.status.success(),
        "{operation} failed: {}",
        output.status
    );
    version_line(&output.stdout).with_context(|| format!("{operation} printed nothing"))
}

/// Refuses a `native` entry of the user config that is no table: the parser finds no
/// key in it, which would read as the default, on.
pub(super) fn native_section_is_a_table(config: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(config).map_err(|error| error.to_string())?;
    let document: DocumentMut = text.parse().map_err(|_| "invalid TOML".to_owned())?;
    match document.get("native") {
        Some(item) if !item.is_table_like() => {
            Err(format!("native is {}, expected a table", item.type_name()))
        }
        _ => Ok(()),
    }
}

/// The first line of `stdout` that is not blank, trimmed and cut to 200 bytes.
pub(super) fn version_line(stdout: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(stdout);
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let cut = line.floor_char_boundary(MAX_VERSION_BYTES);
    Some(line[..cut].trim_end().to_owned())
}
