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
//! hidden-path denies and, last, the read-only re-allows of the map stores
//! below a hidden path.
//! Every path rule names each spelling a process may use (`spellings`).
//! The profile renders on every host, so its contracts run on Linux too.
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::seatbelt_host_files::toolchain_file_rules;
pub use super::seatbelt_host_files::HostFiles;
use crate::os_confine::roots::overlaps;
use crate::os_confine::seatbelt::{quote, rule, spellings, with_targets};

/// What one macOS boundary may reach. Every root is an absolute path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatbeltBoundarySpec {
    /// The canonical worktree: readable and writable below it, less
    /// `protected`. The root node's own metadata is read-only, so `touch`,
    /// `chmod` or `xattr` on it, `rsync -a` into it and `tar -x` of a `./`
    /// entry fail.
    pub worktree: PathBuf,
    /// The canonical private temp directory (`TMPDIR`): readable, writable.
    pub tmp: PathBuf,
    /// The canonical private Codex home: readable and writable below it,
    /// less the auth files and the configuration and instructions in it.
    pub codex_home: PathBuf,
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
const SESSIONS: &str = "sessions";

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
/// path holding a control character.
pub fn profile_with(spec: &SeatbeltBoundarySpec, host: &HostFiles) -> Result<String> {
    validate(spec)?;
    let mut rules = String::from(BASE_RULES);
    rules.push_str(PROCESS_RULES);
    let services: Vec<String> = MACH_SERVICES
        .iter()
        .map(|name| format!("(global-name \"{name}\")"))
        .collect();
    rules.push_str(&format!("(allow mach-lookup {})", services.concat()));
    rules.push_str(&network_rules(spec)?);
    let readable: Vec<&PathBuf> = [&spec.worktree, &spec.tmp, &spec.codex_home]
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
    Ok(rules)
}

/// Writes below the worktree, the temp directory and the Codex home, less the
/// fixed entries of the home and the worktree and home nodes themselves.
/// Seatbelt checks only a rename's source and destination, so a writable
/// node could be moved away and replaced by a prepared directory; the literal
/// deny refuses its rename, removal and mode change while entries below it
/// are still created. Codex creates its SQLite state databases with their
/// `-wal`/`-shm` files, `tmp/arg0-macos` (its PATH aliases), `skills/.system`
/// and other state across its home; the home is private to this invocation
/// and removed at retire. The kernel matches these paths with the volume's
/// case rules, so on a case-insensitive volume `CONFIG.TOML` is denied too.
fn write_rules(spec: &SeatbeltBoundarySpec) -> Result<String> {
    let writable = [
        spec.worktree.clone(),
        spec.tmp.clone(),
        spec.codex_home.clone(),
    ];
    let mut rules = rule("allow file-write*", "subpath", &writable)?;
    let fixed: Vec<PathBuf> = super::mounts::AUTH_FILES
        .iter()
        .chain(&READ_ONLY_HOME_ENTRIES)
        .map(|name| spec.codex_home.join(name))
        .collect();
    rules.push_str(&rule("deny file-write*", "subpath", &fixed)?);
    let nodes = [spec.codex_home.clone(), spec.worktree.clone()];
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

/// The refusals [`profile_with`] documents.
fn validate(spec: &SeatbeltBoundarySpec) -> Result<()> {
    let named = [
        ("worktree", &spec.worktree),
        ("temp directory", &spec.tmp),
        ("Codex home", &spec.codex_home),
    ];
    for (what, path) in named {
        canonical_dir(what, path)?;
    }
    let sessions = spec.codex_home.join(SESSIONS);
    canonical_dir("Codex sessions directory", &sessions)?;
    let writable = [&spec.worktree, &spec.tmp, &spec.codex_home];
    for (index, (what, path)) in named.iter().enumerate() {
        for (other, other_path) in &named[index + 1..] {
            if overlaps(path, other_path) {
                bail!(
                    "the boundary's {what} {} and {other} {} overlap",
                    path.display(),
                    other_path.display()
                );
            }
        }
    }
    refuse_covering("protected", &spec.protected, &writable)?;
    refuse_covering("hidden", &spec.hidden, &writable)?;
    refuse_writable_socket(&spec.proxy_socket, &writable)?;
    let roots = spec
        .read_roots
        .iter()
        .chain(&spec.protected)
        .chain(&spec.hidden);
    for path in roots {
        anyhow::ensure!(path.is_absolute(), "{} is not absolute", path.display());
    }
    Ok(())
}

/// Refuses a proxy socket that, in any spelling or at its target, lies below
/// a writable root: the worker could replace it with its own listener.
fn refuse_writable_socket(socket: &Path, writable: &[&PathBuf]) -> Result<()> {
    anyhow::ensure!(
        socket.is_absolute(),
        "the proxy socket {} is not absolute",
        socket.display()
    );
    let forms = with_targets(&[socket.to_path_buf()]);
    let spelled = forms.iter().flat_map(|form| spellings(form));
    for form in spelled {
        if let Some(root) = writable.iter().find(|root| form.starts_with(root)) {
            bail!(
                "the proxy socket {} lies below the writable {}",
                socket.display(),
                root.display()
            );
        }
    }
    Ok(())
}

/// `path` is an absolute directory reached without a symlink: a writable
/// root named through a link would let its target change under the rules.
fn canonical_dir(what: &str, path: &Path) -> Result<()> {
    let canonical = path
        .canonicalize()
        .with_context(|| format!("resolve the boundary's {what} {}", path.display()))?;
    if canonical != path {
        bail!(
            "the boundary's {what} {} is not canonical (it resolves to {}); a symlinked root is refused",
            path.display(),
            canonical.display()
        );
    }
    anyhow::ensure!(
        canonical.is_dir(),
        "the boundary's {what} {} is not a directory",
        path.display()
    );
    Ok(())
}

/// Refuses a `kind` path that, at its own spelling or its target, is or
/// contains a writable root: its deny would take that root away.
fn refuse_covering(kind: &str, paths: &[PathBuf], writable: &[&PathBuf]) -> Result<()> {
    for path in with_targets(paths) {
        if let Some(root) = writable.iter().find(|root| root.starts_with(&path)) {
            bail!(
                "the {kind} path {} covers the writable root {}",
                path.display(),
                root.display()
            );
        }
    }
    Ok(())
}
