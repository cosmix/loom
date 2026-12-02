//! OS boundary for host verification. Only the working tree, private scratch and
//! the command's Cargo home (see `os_confine::scratch`) are writable, plus a
//! private /tmp and /var/tmp under bubblewrap; runtime and compiler
//! installation directories and a linked worktree's Git metadata
//! (`confine_git.rs`) are readable. Verification denies network access, bar
//! this host's loopback for a stage that sets `allow_local_binding`;
//! plan-approved provisioning can fetch dependencies. Warm uv and Bun caches are
//! read-only lowers beneath each command's private cache (`os_confine::scratch`).
//! A missing or unusable OS facility fails before executing repository code.
//! A command may start below its working tree's root (a package of a monorepo);
//! the whole tree stays visible so sibling packages and shared stores resolve.
//! A stage's cache root (`crate::stage_cache`) is writable too; its variables
//! replace the per-command caches and their overlays. Host build-cache seeds and
//! toolchains installed under the home are readable for every command.
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[cfg(target_os = "linux")]
use crate::os_confine::bwrap;
use crate::os_confine::env;
#[cfg(target_os = "linux")]
use crate::os_confine::roots::{self, ReadRoots};
use crate::os_confine::scratch::CargoScratch;
use crate::stage_cache::{go_proxy, host_env_from_process, Consumer, StageCache};

use crate::verify::criteria::MemoryJournals;

#[path = "confine_git.rs"]
pub(super) mod git_roots;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[path = "confine_protected.rs"]
pub(in crate::verify::criteria) mod protected;

// Linux test builds render the profile for its policy contracts.
#[cfg(any(target_os = "macos", all(test, target_os = "linux")))]
#[path = "confine_seatbelt.rs"]
mod seatbelt;
#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
pub(crate) use seatbelt::seatbelt_profile;

#[path = "confine_paths.rs"]
mod paths;
use paths::{confined_tree, resolve_program};
#[cfg(target_os = "macos")]
use seatbelt::platform_command;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NetworkAccess {
    /// No IP networking. Under bubblewrap the command still has the loopback
    /// of its private network namespace.
    Denied,
    /// [`NetworkAccess::Denied`] plus this host's loopback, for a stage that
    /// sets `sandbox.network.allow_local_binding`. Only Seatbelt renders a
    /// rule for it (`confine_seatbelt.rs`); bubblewrap needs none.
    Loopback,
    /// Approved package setup: the network, DNS included.
    Provision,
}

/// What a boundary grants beyond the tree and the command's scratch.
#[derive(Default)]
pub(super) struct Grants<'a> {
    /// A linked worktree's Git metadata, read-only.
    pub(super) git: Option<&'a git_roots::GitDirs>,
    /// The canonical stage cache root, writable.
    pub(super) cache_root: Option<&'a Path>,
    /// The plan's memory journals outside the tree, read-only
    /// (`confine_protected`).
    pub(super) memory_journals: Option<&'a MemoryJournals>,
}

impl Grants<'_> {
    /// The environment the stage cache's seeds are named from, when there is a
    /// stage cache: loom's own, so a seed's read root and the variable naming
    /// it agree.
    pub(super) fn seed_env(&self) -> Option<BTreeMap<String, OsString>> {
        self.cache_root.map(|_| host_env_from_process())
    }
}

/// Wrap `original` to start in its working directory with read-write access to
/// `tree`, the working tree containing it (the working directory when `None`),
/// and to `cache`, the stage's build-cache root, when given. `journals`, when
/// given, are readable and read-only beside the tree.
pub(super) fn wrap(
    original: &Command,
    tree: Option<&Path>,
    network: NetworkAccess,
    cache: Option<&StageCache>,
    journals: Option<&MemoryJournals>,
) -> Result<(Command, CargoScratch, Option<git_roots::GitDirs>)> {
    let cwd = original
        .get_current_dir()
        .context("confined command needs a working directory")?
        .canonicalize()
        .context("resolve confined working directory")?;
    let tree = confined_tree(tree, &cwd)?;
    let git = git_roots::git_dirs(&tree, network);
    let resolved_program = resolve_program(original, &cwd)?;
    let cache_root = cache
        .map(|cache| cache.ensure().context("prepare the stage build cache"))
        .transpose()?;
    // Grant, bind and variables name the one canonical root: the configured
    // one can reach it through a symlink the boundary would not recreate.
    let cache = cache
        .zip(cache_root.as_ref())
        .map(|(cache, root)| cache.clone().at_root(root.clone()));
    // Only bubblewrap can bind a private directory at the host's Cargo home path.
    let mount = cfg!(target_os = "linux");
    let scratch = CargoScratch::prepare(original, &tree, mount, cache.is_some())?;
    let grants = Grants {
        git: git.as_ref(),
        cache_root: cache_root.as_deref(),
        memory_journals: journals,
    };
    let mut command = platform_command(
        original,
        &tree,
        &cwd,
        &resolved_program,
        &scratch,
        network,
        &grants,
    )?;
    apply_environment(&mut command, original, &scratch, cache.as_ref(), &tree);
    if let (Some(root), NetworkAccess::Provision) = (cache_root.as_deref(), network) {
        provision_go_proxy(&mut command, root, &tree);
    }
    prepare_spawn(&mut command, &cwd);
    Ok((command, scratch, git))
}

/// Provisioning fetches, so Go takes the session's proxy chain after the seed
/// instead of a host job's `off`; the seed is refused on the writable roots
/// the cache's environment refuses it on.
fn provision_go_proxy(command: &mut Command, cache_root: &Path, tree: &Path) {
    let proxy = go_proxy(
        Consumer::Session,
        &host_env_from_process(),
        &[cache_root, tree],
    );
    command.env("GOPROXY", proxy);
}

/// Start in `cwd` with no input and piped output. The spawn chooses the
/// command's session and process group (`PreparedCommand::spawn_retaining_resources`).
fn prepare_spawn(command: &mut Command, cwd: &Path) {
    command
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
}

/// `original`'s environment with private tool state from `scratch`. Git reads
/// no global config: the user's is unreadable inside the boundary, and Git
/// fails on a config file it cannot open (Seatbelt denies the read). A stage
/// cache replaces the scratch's package-manager caches: its variables come
/// after the scratch's so the stage's caches win. `PATH` and the
/// developer-tools variables are already on `original`
/// (`confine.rs::apply_confined_environment`), where the program is resolved;
/// seeds resolve from loom's own environment.
fn apply_environment(
    command: &mut Command,
    original: &Command,
    scratch: &CargoScratch,
    cache: Option<&StageCache>,
    tree: &Path,
) {
    command.env_clear();
    command.envs(original.get_envs().filter_map(|(k, v)| v.map(|v| (k, v))));
    scratch.apply_environment(command);
    if let Some(cache) = cache {
        let host = host_env_from_process();
        let cache = cache.clone().with_socket_dir(scratch.sccache_socket_dir());
        command.envs(cache.environment(Consumer::HostJob, tree, &host, None));
    }
    // Bubblewrap mounts a private /tmp, so temporary files need no scratch
    // path there; inside a session that path lies under the harness's own
    // /tmp/claude-<uid>, which tests and hooks treat specially.
    let tmp = if cfg!(target_os = "linux") {
        Path::new("/tmp")
    } else {
        scratch.path()
    };
    command.envs(env::fixed_tool_env(tmp));
}

/// The working tree, the command's scratch, and its Cargo home when that is a
/// persistent per-tree directory, and the stage cache root when granted.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn writable_roots<'a>(
    tree: &'a Path,
    scratch: &'a CargoScratch,
    grants: &Grants<'a>,
) -> Vec<&'a Path> {
    [tree, scratch.path()]
        .into_iter()
        .chain(scratch.linked_cargo_home())
        .chain(grants.cache_root)
        .collect()
}

#[cfg(target_os = "linux")]
fn platform_command(
    original: &Command,
    tree: &Path,
    cwd: &Path,
    program: &Path,
    scratch: &CargoScratch,
    network: NetworkAccess,
    grants: &Grants<'_>,
) -> Result<Command> {
    let mut command = bwrap::base(network == NetworkAccess::Provision, None)?;
    let writable = writable_roots(tree, scratch, grants);
    for root in &writable {
        bwrap::bind(&mut command, root);
    }
    command.arg("--chdir").arg(cwd);
    let environment = roots::command_environment(original);
    let read_roots = ReadRoots::beside(&environment, &writable, grants.seed_env().as_ref());
    bwrap::bind_read_roots(&mut command, read_roots.roots(), scratch.cargo_mount());
    for (source, upper, work, target) in scratch.cache_overlays() {
        command.arg("--overlay-src").arg(source);
        command.arg("--overlay").arg(upper).arg(work).arg(target);
    }
    for root in grants.git.into_iter().flat_map(|git| &git.roots) {
        bwrap::ro_bind(&mut command, root);
    }
    protected::bind(&mut command, &protected::protected(tree));
    if let Some(journals) = grants.memory_journals {
        protected::bind_memory_journals(&mut command, journals);
    }
    bind_resolver_target(&mut command, Path::new("/etc/resolv.conf"))?;
    // The new root is a writable tmpfs in which `--bind` created the working
    // tree's parents; left writable, writes outside the working tree and the
    // private temporary directories would succeed privately instead of failing
    // as the Seatbelt profile makes them.
    bwrap::finish(&mut command, program, original.get_args());
    Ok(command)
}

/// /etc can contain a resolver symlink into /run, which stays hidden. Expose
/// only its target file, read-only, so the link resolves as it does outside,
/// without granting access to host sockets. A target that is absent (hidden by
/// an enclosing sandbox) leaves the link dangling there too, so nothing binds.
#[cfg(target_os = "linux")]
fn bind_resolver_target(command: &mut Command, resolver: &Path) -> Result<()> {
    if !resolver.is_symlink() {
        return Ok(());
    }
    match resolver.canonicalize() {
        Ok(target) => bwrap::ro_bind(command, &target),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("resolve the DNS configuration"),
    }
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn platform_command(
    _: &Command,
    _: &Path,
    _: &Path,
    _: &Path,
    _: &CargoScratch,
    _: NetworkAccess,
    _: &Grants<'_>,
) -> Result<Command> {
    anyhow::bail!("confined verification is unsupported on this platform")
}

#[cfg(test)]
pub(super) fn launcher() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return Path::new("/usr/bin/sandbox-exec")
        .is_file()
        .then(|| PathBuf::from("/usr/bin/sandbox-exec"));
    #[cfg(target_os = "linux")]
    return which::which("bwrap").ok();
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    None
}

#[cfg(test)]
#[path = "confine_host_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "confine_host_tool_tests.rs"]
mod tool_tests;

#[cfg(test)]
#[path = "confine_cargo_home_tests.rs"]
mod cargo_home_tests;

#[cfg(test)]
#[path = "confine_stage_cache_tests.rs"]
mod stage_cache_tests;

#[cfg(all(test, target_os = "linux"))]
#[path = "confine_warm_cache_tests.rs"]
mod warm_cache_tests;
