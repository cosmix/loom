//! The Seatbelt profile of the macOS native boundary. It wraps the trusted
//! bridge and everything Codex starts: one profile is the only boundary, as
//! macOS refuses a sandbox started inside another one.
//!
//! Rule order is the policy: Seatbelt applies the last matching rule. The
//! profile denies by default, then allows runtime access, the two network
//! endpoints, reads below the read roots and writes below the writable roots
//! less the fixed entries of the private Codex home and the worktree and home
//! nodes themselves; then the toolchain files outside them (the completion
//! profile's: the directories above the worktree listable, the Cargo files
//! there hidden and each `package.json` there readable, the host Cargo home's
//! state files readable and its config hidden, the per-user Git files
//! readable); after those come the protected-path write denies, the
//! hidden-path denies and the read-only re-allows of the map stores below a
//! hidden path. An agy profile ends with its denied paths (the operator's agy
//! state, the login home, every other run and every lease), then re-allows
//! its own run directory below them.
//! Every path rule names each spelling a process may use (`spellings`).
//! The profile renders on every host, so its contracts run on Linux too.
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::seatbelt_host_files::toolchain_file_rules;
pub use super::seatbelt_host_files::HostFiles;
use crate::os_confine::seatbelt::{quote, rule, spellings, with_targets};

#[path = "seatbelt_validate.rs"]
mod validate;

#[cfg(test)]
#[path = "seatbelt_agy_tests.rs"]
mod agy_tests;

/// The provider home of one macOS boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeatbeltHome {
    /// The canonical private Codex home: readable and writable below it,
    /// less the auth files and the configuration and instructions in it.
    Codex(PathBuf),
    /// The canonical agy run directory (the boundary's `HOME`, holding
    /// agy's state directory `.gemini` and the temp directory): readable and
    /// writable below it, its node read-only. Every `denied` path (and its
    /// target) is neither readable nor writable, even below a read root,
    /// except the run directory itself.
    Agy {
        run_dir: PathBuf,
        denied: Vec<PathBuf>,
    },
}

impl SeatbeltHome {
    /// The home directory: the Codex home or the run directory.
    fn root(&self) -> &PathBuf {
        match self {
            SeatbeltHome::Codex(codex_home) => codex_home,
            SeatbeltHome::Agy { run_dir, .. } => run_dir,
        }
    }
}

/// The [`SeatbeltHome::Agy`] of the agy run directory `run_dir`: denied are
/// the operator's agy state `$HOME/.gemini` and `$HOME/.config/antigravity`
/// (when `host_home` is known) and the whole `agy_root`, which holds the
/// login home, every run directory and every lease. The run directory lies
/// below `agy_root` and is re-allowed after the denies. Compiled on every
/// host so the profile contracts render an agy home on Linux; its only
/// production caller is the macOS launch.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn agy_seatbelt_home(
    run_dir: &Path,
    host_home: Option<&Path>,
    agy_root: &Path,
) -> SeatbeltHome {
    let mut denied: Vec<PathBuf> = host_home
        .map(|home| [home.join(".gemini"), home.join(".config/antigravity")])
        .into_iter()
        .flatten()
        .collect();
    denied.push(agy_root.to_path_buf());
    SeatbeltHome::Agy {
        run_dir: run_dir.to_path_buf(),
        denied,
    }
}

/// What one macOS boundary may reach. Every root is an absolute path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatbeltBoundarySpec {
    /// The canonical worktree: readable, and with `worktree_writable`
    /// writable below it, less `protected`. The root node's own metadata is
    /// read-only, so `touch`, `chmod` or `xattr` on it, `rsync -a` into it
    /// and `tar -x` of a `./` entry fail.
    pub worktree: PathBuf,
    /// The canonical private temp directory (`TMPDIR`): readable, writable.
    /// An agy one lies below the run directory.
    pub tmp: PathBuf,
    /// The provider home.
    pub home: SeatbeltHome,
    /// Read-only roots: installation and toolchain directories, the loom and
    /// codex binaries or the codex release, and Git metadata.
    pub read_roots: Vec<PathBuf>,
    /// Paths no write may reach, applied after the writable roots; a symlink
    /// is protected at its own path and at its target.
    pub protected: Vec<PathBuf>,
    /// Paths neither read nor written, applied after every allow; a symlink
    /// is hidden at its own path and at its target.
    pub hidden: Vec<PathBuf>,
    /// The proxy's Unix socket: the only socket the boundary may connect to.
    pub proxy_socket: PathBuf,
    /// The bridge's prebound loopback port: the only IP endpoint reachable.
    pub bridge_port: u16,
    /// Whether the worktree is writable; without, it stays readable and no
    /// write rule names it.
    pub worktree_writable: bool,
}

/// dyld opens the root directory while discovering the system Cryptex cache,
/// hence the literal `/`. Metadata stays readable everywhere: tools stat the
/// directories above their working directory; contents stay denied.
const BASE_RULES: &str = "(version 1)(deny default)\
(allow file-read-metadata)(allow file-read* (literal \"/\"))";

/// Processes start, fork and inspect only their own sandbox; `same-sandbox`
/// signals let Codex stop the commands it starts, never the supervisor, the
/// daemon or another user process. `sysctl-read` stays unfiltered: runtimes
/// read CPU, memory and OS-version names that differ per release, and no
/// sysctl is writable. The `apple.cfprefs.` shared memory is the preferences
/// change counter `CFPreferencesAppSynchronize` reads: Codex synchronizes its
/// managed preferences domain at start and exits when that fails. No
/// `user-preference-read` is granted, so no preference value is readable.
const PROCESS_RULES: &str = "(allow process-exec process-fork)\
(allow process-info* (target same-sandbox))\
(allow signal (target same-sandbox))(allow sysctl-read)\
(allow ipc-posix-shm-read* (ipc-posix-name-prefix \"apple.cfprefs.\"))";

/// The Mach services the app-server and ordinary build tools need: user and
/// group lookups, the TLS trust evaluation Codex runs for its tunnelled
/// requests, notifications (time zone changes, libinfo cache flushes) and
/// the per-user preferences agent the managed-preferences synchronize asks.
/// No DNS: every outbound request goes through the proxy, which resolves.
/// Revisit when the installed-Codex lifecycle test reports a denied lookup.
pub(super) const MACH_SERVICES: [&str; 9] = [
    "com.apple.cfprefsd.agent",
    "com.apple.system.opendirectoryd.libinfo",
    "com.apple.system.opendirectoryd.membership",
    "com.apple.system.notification_center",
    "com.apple.trustd",
    "com.apple.trustd.agent",
    "com.apple.SecurityServer",
    "com.apple.ocspd",
    "com.apple.cfprefsd.daemon",
];

/// The Codex home directory holding the rollouts reclaimed after a release.
pub(super) const SESSIONS: &str = "sessions";

/// Entries of the private Codex home that stay read-only although the home
/// is writable, besides the copied auth files: the global instructions
/// (`AGENTS.override.md` wins over `AGENTS.md`), the configuration, the
/// `.env` whose variables Codex sets in its own environment at startup,
/// hooks, execpolicy rules and agent roles, so none written inside the
/// boundary loads in a Codex started there. Codex creates none of them at
/// startup. Each is denied as a subtree, so neither the entry nor anything
/// below it can be created. A Codex release that loads another file from its
/// home stays writable there until it is listed here.
const READ_ONLY_HOME_ENTRIES: [&str; 7] = [
    "AGENTS.md",
    "AGENTS.override.md",
    "config.toml",
    ".env",
    "hooks.json",
    "rules",
    "agents",
];

/// [`profile_with`] for a boundary with no host Cargo home or `HOME`.
#[cfg(test)]
pub fn profile(spec: &SeatbeltBoundarySpec) -> Result<String> {
    profile_with(spec, &HostFiles::default())
}

/// The profile confining one macOS native boundary to `spec`, with the
/// toolchain files of `host` reachable. Refuses a non-canonical or symlinked
/// writable root, overlapping writable roots, a protected or hidden path that
/// contains a writable root, a proxy socket below a writable root and any
/// path holding a control character; for an agy home also what
/// [`SeatbeltHome::Agy`] needs (`validate`).
pub fn profile_with(spec: &SeatbeltBoundarySpec, host: &HostFiles) -> Result<String> {
    validate::validate(spec)?;
    let mut rules = String::from(BASE_RULES);
    rules.push_str(PROCESS_RULES);
    let services: Vec<String> = MACH_SERVICES
        .iter()
        .map(|name| format!("(global-name \"{name}\")"))
        .collect();
    rules.push_str(&format!("(allow mach-lookup {})", services.concat()));
    rules.push_str(&network_rules(spec)?);
    let readable: Vec<&PathBuf> = [&spec.worktree, &spec.tmp, spec.home.root()]
        .into_iter()
        .chain(&spec.read_roots)
        .collect();
    for root in &readable {
        rules.push_str(&rule(
            "allow file-read*",
            "subpath",
            std::slice::from_ref(*root),
        )?);
    }
    rules.push_str(&write_rules(spec)?);
    rules.push_str("(allow file-write-data (literal \"/dev/null\"))");
    rules.push_str(&toolchain_file_rules(&spec.worktree, &readable, host)?);
    rules.push_str(&rule(
        "deny file-write*",
        "subpath",
        &with_targets(&spec.protected),
    )?);
    let hidden = with_targets(&spec.hidden);
    rules.push_str(&rule("deny file-read* file-write*", "subpath", &hidden)?);
    let maps = super::mounts::map_store_roots(&spec.worktree);
    rules.push_str(&rule("allow file-read*", "subpath", &maps)?);
    if let SeatbeltHome::Agy { run_dir, denied } = &spec.home {
        rules.push_str(&agy_denied_rules(run_dir, denied)?);
    }
    Ok(rules)
}

/// Last: no read or write reaches a `denied` path, at its own spelling or
/// its target, so the operator's agy state, the login home, every other run
/// directory and every lease stay out of reach even below a read root; then
/// reads and writes below `run_dir` (inside the agy root) are granted again
/// and its node is read-only again, as [`write_rules`] made it.
fn agy_denied_rules(run_dir: &Path, denied: &[PathBuf]) -> Result<String> {
    let run_dir = [run_dir.to_path_buf()];
    let mut rules = rule(
        "deny file-read* file-write*",
        "subpath",
        &with_targets(denied),
    )?;
    rules.push_str(&rule("allow file-read* file-write*", "subpath", &run_dir)?);
    rules.push_str(&rule("deny file-write*", "literal", &run_dir)?);
    Ok(rules)
}

/// Writes below the worktree (with `worktree_writable`), the temp directory
/// and the Codex home, less the fixed entries of the home and the worktree
/// and home nodes themselves; for an agy home, below the worktree (with
/// `worktree_writable`) and the run directory, less both nodes.
/// Seatbelt checks only a rename's source and destination, so a writable
/// node could be moved away and replaced by a prepared directory; the literal
/// deny refuses its rename, removal and mode change while entries below it
/// are still created. Codex creates its SQLite state databases with their
/// `-wal`/`-shm` files, `tmp/arg0-macos` (its PATH aliases), `skills/.system`
/// and other state across its home; the home is private to this invocation
/// and removed at retire. agy fills `.gemini` below its run directory, which
/// is private to the run and removed after a proven release. The kernel
/// matches these paths with the volume's case rules, so on a
/// case-insensitive volume `CONFIG.TOML` is denied too.
fn write_rules(spec: &SeatbeltBoundarySpec) -> Result<String> {
    let worktree = spec
        .worktree_writable
        .then(|| spec.worktree.clone())
        .into_iter();
    let (writable, fixed): (Vec<PathBuf>, Vec<PathBuf>) = match &spec.home {
        SeatbeltHome::Codex(codex_home) => (
            worktree
                .clone()
                .chain([spec.tmp.clone(), codex_home.clone()])
                .collect(),
            super::mounts::AUTH_FILES
                .iter()
                .chain(&READ_ONLY_HOME_ENTRIES)
                .map(|name| codex_home.join(name))
                .collect(),
        ),
        SeatbeltHome::Agy { run_dir, .. } => (
            worktree.clone().chain([run_dir.clone()]).collect(),
            Vec::new(),
        ),
    };
    let mut rules = rule("allow file-write*", "subpath", &writable)?;
    rules.push_str(&rule("deny file-write*", "subpath", &fixed)?);
    let nodes: Vec<PathBuf> = [spec.home.root().clone()]
        .into_iter()
        .chain(worktree)
        .collect();
    rules.push_str(&rule("deny file-write*", "literal", &nodes)?);
    Ok(rules)
}

/// Outbound only to the bridge's exact loopback port and the proxy socket in
/// every spelling; inbound only to that port, where the bridge accepts on the
/// listener it inherited already bound, so no bind is granted at all. The
/// loopback name covers `127.0.0.1` and `::1`, never another port.
fn network_rules(spec: &SeatbeltBoundarySpec) -> Result<String> {
    let port = spec.bridge_port;
    anyhow::ensure!(port != 0, "the bridge port must be a bound port, not 0");
    let mut rules = format!(
        "(allow network-outbound (remote ip \"localhost:{port}\"))\
         (allow network-inbound (local ip \"localhost:{port}\"))"
    );
    let mut sockets = vec![spec.proxy_socket.clone()];
    let parent = spec.proxy_socket.parent();
    let name = spec.proxy_socket.file_name();
    if let (Some(parent), Some(name)) = (parent, name) {
        if let Ok(canonical) = parent.canonicalize() {
            sockets.push(canonical.join(name));
        }
    }
    let mut spelled: Vec<PathBuf> = Vec::new();
    for socket in sockets.iter().flat_map(|socket| spellings(socket)) {
        if spelled.contains(&socket) {
            continue;
        }
        spelled.push(socket.clone());
        rules.push_str(&format!(
            "(allow network-outbound (remote unix-socket (path-literal {})))",
            quote(&socket)?
        ));
    }
    Ok(rules)
}
