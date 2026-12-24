//! Reliable session PID tracking and process discovery.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
const PROCESS_DISCOVERY_PROBE_TIMEOUT: Duration = Duration::from_secs(2);

#[cfg(target_os = "macos")]
fn run_process_discovery_probe(
    program: &str,
    args: &[&str],
    operation: impl Into<String>,
) -> Option<std::process::Output> {
    let mut command = Command::new(program);
    command.args(args);
    crate::process::run_bounded_output(&mut command, PROCESS_DISCOVERY_PROBE_TIMEOUT, operation)
        .ok()
}

pub fn pids_dir(work_dir: &Path) -> PathBuf {
    work_dir.join("pids")
}

pub fn wrappers_dir(work_dir: &Path) -> PathBuf {
    work_dir.join("wrappers")
}

pub fn create_pid_dir(work_dir: &Path) -> Result<()> {
    let dir = pids_dir(work_dir);
    fs::create_dir_all(&dir)
        .with_context(|| format!("Failed to create pids directory: {}", dir.display()))
}

pub fn create_wrappers_dir(work_dir: &Path) -> Result<()> {
    let dir = wrappers_dir(work_dir);
    fs::create_dir_all(&dir)
        .with_context(|| format!("Failed to create wrappers directory: {}", dir.display()))
}

/// Get the path to a PID file for a tracking key.
///
/// `pid_key` is the per-session tracking key (`tracking_key` + `session.id`),
/// NOT a bare stage id — consecutive sessions for the same stage must not share
/// a PID file, or liveness for an old session would read the new session's PID.
pub fn pid_file_path(work_dir: &Path, pid_key: &str) -> PathBuf {
    pids_dir(work_dir).join(format!("{pid_key}.pid"))
}

/// Get the path to a wrapper script for a tracking key.
pub fn wrapper_script_path(work_dir: &Path, pid_key: &str) -> PathBuf {
    wrappers_dir(work_dir).join(format!("{pid_key}-wrapper.sh"))
}

/// The script claude runs ahead of every Bash command of the session
/// (`wrapper::command_env`).
pub fn command_env_path(work_dir: &Path, pid_key: &str) -> PathBuf {
    wrappers_dir(work_dir).join(format!("{pid_key}-env.sh"))
}

pub type PidEntry = crate::process::ProcessIdentity;

/// Read the PID (and optional start-time) from a PID file.
///
/// File format written by the wrapper script:
/// - line 1: the PID
/// - line 2 (optional): the process start-time in clock ticks
/// - line 3 (optional): the versioned tracking-key owner marker
///
/// Returns `None` if the file doesn't exist or the first line isn't a valid PID.
pub fn read_pid_entry(work_dir: &Path, pid_key: &str) -> Option<PidEntry> {
    let path = pid_file_path(work_dir, pid_key);
    let contents = fs::read_to_string(&path).ok()?;
    let mut lines = contents.lines();
    let pid: u32 = lines.next()?.trim().parse().ok()?;
    let start_time = lines.next().and_then(|s| s.trim().parse::<u64>().ok());
    Some(PidEntry { pid, start_time })
}

/// Crash-atomically persist the complete process identity observed by Loom.
pub fn write_pid_entry(work_dir: &Path, pid_key: &str, entry: PidEntry) -> Result<()> {
    create_pid_dir(work_dir)?;
    let path = pid_file_path(work_dir, pid_key);
    let owner = fs::read_to_string(&path).ok().and_then(|s| {
        s.lines()
            .nth(2)
            .filter(|line| line.starts_with("loom-owner:"))
            .map(str::to_owned)
    });
    let mut contents = format!("{}\n", entry.pid);
    if let Some(start_time) = entry.start_time {
        contents.push_str(&format!("{start_time}\n"));
    } else if owner.is_some() {
        contents.push('\n');
    }
    if let Some(owner) = owner {
        contents.push_str(&format!("{owner}\n"));
    }
    crate::fs::locking::locked_write(&path, &contents)
        .with_context(|| format!("Failed to persist PID identity: {}", path.display()))
}

pub fn remove_pid_file(work_dir: &Path, pid_key: &str) {
    let path = pid_file_path(work_dir, pid_key);
    let _ = fs::remove_file(path);
}

/// Remove the wrapper script and the command script beside it.
pub fn remove_wrapper_script(work_dir: &Path, pid_key: &str) {
    let _ = fs::remove_file(wrapper_script_path(work_dir, pid_key));
    let _ = fs::remove_file(command_env_path(work_dir, pid_key));
}

pub fn cleanup_stage_files(work_dir: &Path, pid_key: &str) {
    remove_pid_file(work_dir, pid_key);
    remove_wrapper_script(work_dir, pid_key);
}

/// Discover the Claude process PID by scanning /proc (Linux)
///
/// Searches for a process whose `/proc/<pid>/environ` exports
/// `LOOM_SESSION_ID=<session_id>` (the marker the wrapper script sets) and
/// whose working directory matches `worktree_path`. The session-id marker is
/// the primary discriminator: it ensures we never latch onto a user's
/// interactive `claude` that happens to share the spawn directory (which for
/// merge/knowledge sessions is the repo root).
///
/// # Arguments
/// * `worktree_path` - The expected working directory of the Claude process
/// * `session_id` - The LOOM_SESSION_ID this session exported (required)
/// * `timeout` - Maximum time to wait for the process to appear
#[cfg(target_os = "linux")]
pub fn discover_claude_pid(
    worktree_path: &Path,
    session_id: &str,
    timeout: Duration,
) -> Option<u32> {
    let deadline = Instant::now() + timeout;
    let canonical_worktree = worktree_path.canonicalize().ok()?;

    while Instant::now() < deadline {
        if let Some(pid) = find_claude_process(&canonical_worktree, session_id) {
            return Some(pid);
        }
        thread::sleep(Duration::from_millis(100));
    }

    None
}

/// Read whether `/proc/<pid>/environ` exports `LOOM_SESSION_ID=<session_id>`.
///
/// `environ` is NUL-separated `KEY=VALUE` records. Returns `false` if the file
/// is unreadable (e.g. process gone or owned by another user).
#[cfg(target_os = "linux")]
fn process_has_session_marker(pid: u32, session_id: &str) -> bool {
    let needle = format!("LOOM_SESSION_ID={session_id}");
    match fs::read(format!("/proc/{pid}/environ")) {
        Ok(bytes) => bytes
            .split(|&b| b == 0)
            .any(|record| record == needle.as_bytes()),
        Err(_) => false,
    }
}

/// Find a Claude process matching this session's LOOM_SESSION_ID marker (Linux).
///
/// The session-id env marker is required; the working-directory match is a
/// secondary sanity check. This prevents `kill_session`'s discovery fallback
/// from ever targeting an unrelated interactive `claude` running at the repo
/// root.
#[cfg(target_os = "linux")]
fn find_claude_process(worktree_path: &Path, session_id: &str) -> Option<u32> {
    let proc_dir = Path::new("/proc");

    let entries = fs::read_dir(proc_dir).ok()?;

    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let pid_str = file_name.to_string_lossy();

        // Skip non-numeric entries
        let pid: u32 = match pid_str.parse() {
            Ok(p) => p,
            Err(_) => continue,
        };

        // Check if this is a claude process
        let cmdline_path = entry.path().join("cmdline");
        if let Ok(cmdline) = fs::read_to_string(&cmdline_path) {
            // cmdline uses null bytes as separators
            if !cmdline.contains("claude") {
                continue;
            }
        } else {
            continue;
        }

        // PRIMARY constraint: the process must carry this session's marker.
        if !process_has_session_marker(pid, session_id) {
            continue;
        }

        // Secondary sanity check: working directory matches the spawn dir.
        let cwd_link = entry.path().join("cwd");
        if let Ok(cwd) = fs::read_link(&cwd_link) {
            // Canonicalize cwd for comparison
            if let Ok(canonical_cwd) = cwd.canonicalize() {
                if canonical_cwd == worktree_path {
                    return Some(pid);
                }
            } else if cwd == worktree_path {
                return Some(pid);
            }
        }
    }

    None
}

/// Discover the Claude process PID using ps and lsof (macOS)
///
/// Searches for a `claude` process whose environment exports
/// `LOOM_SESSION_ID=<session_id>` (the marker the wrapper script sets) and
/// whose working directory matches `worktree_path`. The session-id marker is
/// the primary discriminator so we never latch onto a user's interactive
/// `claude` sharing the spawn directory.
///
/// # Arguments
/// * `worktree_path` - The expected working directory of the Claude process
/// * `session_id` - The LOOM_SESSION_ID this session exported (required)
/// * `timeout` - Maximum time to wait for the process to appear
#[cfg(target_os = "macos")]
pub fn discover_claude_pid(
    worktree_path: &Path,
    session_id: &str,
    timeout: Duration,
) -> Option<u32> {
    let deadline = Instant::now() + timeout;
    let canonical_worktree = worktree_path.canonicalize().ok()?;

    while Instant::now() < deadline {
        if let Some(pid) = find_claude_process(&canonical_worktree, session_id) {
            return Some(pid);
        }
        thread::sleep(Duration::from_millis(100));
    }

    None
}

/// Whether a process's environment (via `ps -Ewww`) exports
/// `LOOM_SESSION_ID=<session_id>` (macOS).
#[cfg(target_os = "macos")]
fn process_has_session_marker(pid: u32, session_id: &str) -> bool {
    let needle = format!("LOOM_SESSION_ID={session_id}");
    let pid_arg = pid.to_string();
    match run_process_discovery_probe(
        "ps",
        &["-E", "-ww", "-p", &pid_arg],
        format!("session environment probe for PID {pid}"),
    ) {
        Some(out) => String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .any(|tok| tok == needle),
        None => false,
    }
}

/// Find a Claude process matching this session's LOOM_SESSION_ID marker (macOS).
///
/// The session-id env marker is required; the working-directory match is a
/// secondary sanity check.
#[cfg(target_os = "macos")]
fn find_claude_process(worktree_path: &Path, session_id: &str) -> Option<u32> {
    // Run ps aux to list all processes
    let output = run_process_discovery_probe("ps", &["aux"], "Claude process listing")?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    // Filter for lines containing "claude"
    for line in stdout.lines() {
        if !line.contains("claude") {
            continue;
        }

        // Parse PID from second column
        // ps aux format: USER PID %CPU %MEM VSZ RSS TTY STAT START TIME COMMAND
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }

        let pid: u32 = match parts[1].parse() {
            Ok(p) => p,
            Err(_) => continue,
        };

        // PRIMARY constraint: the process must carry this session's marker.
        if !process_has_session_marker(pid, session_id) {
            continue;
        }

        // Secondary sanity check: working directory matches the spawn dir.
        if let Some(cwd) = get_process_cwd_macos(pid) {
            if let Ok(canonical_cwd) = cwd.canonicalize() {
                if canonical_cwd == worktree_path {
                    return Some(pid);
                }
            } else if cwd == worktree_path {
                return Some(pid);
            }
        }
    }

    None
}

/// Get the current working directory of a process using lsof (macOS)
#[cfg(target_os = "macos")]
fn get_process_cwd_macos(pid: u32) -> Option<PathBuf> {
    let pid_arg = pid.to_string();
    let output = run_process_discovery_probe(
        "lsof",
        &["-a", "-d", "cwd", "-Ffn", "-p", &pid_arg],
        format!("process cwd probe for PID {pid}"),
    )?;

    cwd_from_lsof_fields(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(any(target_os = "macos", test))]
fn cwd_from_lsof_fields(text: &str) -> Option<PathBuf> {
    let mut is_cwd = false;
    for line in text.lines() {
        if let Some(descriptor) = line.strip_prefix('f') {
            is_cwd = descriptor == "cwd";
        } else if is_cwd {
            if let Some(path) = line.strip_prefix('n').filter(|path| !path.is_empty()) {
                return Some(PathBuf::from(path));
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "pid_tracking_tests.rs"]
mod tests;
