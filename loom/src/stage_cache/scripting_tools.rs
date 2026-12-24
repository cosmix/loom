//! Cache variables of the scripting ecosystems and of developer tools.
//!
//! A tool listed here writes its cache to a home directory a session cannot
//! write. Its variable moves only caches, downloaded packages or environments
//! built from them, never the operator's configuration or credentials. A tool
//! whose directory also holds host installs or configuration is redirected
//! only while the host has none ([`WHEN_ABSENT`]). Tools that honour
//! `XDG_CACHE_HOME` on every platform (Hugging Face, pre-commit, Helm,
//! LuaRocks, renv, corepack, RuboCop) need nothing.
//!
//! Left out, because each breaks a build it is set for:
//! - `TF_PLUGIN_CACHE_DIR`: Terraform refuses a directory that does not exist;
//!   its providers go into the project's `.terraform` without it.
//! - `NX_CACHE_DIRECTORY`, `NX_WORKSPACE_DATA_DIRECTORY`: Nx refuses a
//!   configured directory below a `/` another user owns, as in a user
//!   namespace; unset, it falls back to `.nx` in the tree.
//! - `TFLINT_PLUGIN_DIR`: it would hide a project's own plugin directory.

use super::seeding::Seeding;
use super::writable::Writable;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The host variables this module reads: package locations, never secrets.
pub(super) const HOST_NAMES: &[&str] = &["HOME", "JULIA_DEPOT_PATH", "GEM_HOME", "GEM_PATH"];

/// Variables whose value is a path below the root, on every platform.
const ROOT_PATHS: &[(&str, &str)] = &[
    // RubyGems searches the host's default gem directories besides GEM_HOME.
    ("GEM_HOME", "gems"),
    ("BUNDLE_USER_CACHE", "bundle"),
    ("COMPOSER_CACHE_DIR", "composer"),
    ("PUB_CACHE", "pub"),
    ("ANALYZER_STATE_LOCATION_OVERRIDE", "dart-analyzer"),
    ("REBAR_CACHE_DIR", "rebar3"),
    ("MIX_INSTALL_DIR", "mix-install"),
    ("ELIXIR_MAKE_CACHE_DIR", "elixir-make"),
    ("PERL_CPANM_HOME", "cpanm"),
    ("POETRY_CACHE_DIR", "poetry"),
    ("PIPENV_CACHE_DIR", "pipenv"),
    ("WORKON_HOME", "virtualenvs"),
    ("HATCH_CACHE_DIR", "hatch"),
    ("HATCH_DATA_DIR", "hatch-data"),
    ("PDM_CACHE_DIR", "pdm"),
    ("PDM_LOG_DIR", "pdm-log"),
    ("BLACK_CACHE_DIR", "black"),
    ("PYLINTHOME", "pylint"),
    ("CONDA_PKGS_DIRS", "conda-pkgs"),
    ("CONDA_ENVS_PATH", "conda-envs"),
    // Yarn 2+ keeps its cache in the global folder and ignores
    // YARN_CACHE_FOLDER unless the project turns the global cache off.
    ("YARN_GLOBAL_FOLDER", "yarn-berry"),
    // In a git worktree Turborepo otherwise writes the main checkout's cache.
    ("TURBO_CACHE_DIR", "turbo"),
    ("npm_package_config_node_gyp_devdir", "node-gyp"),
    ("electron_config_cache", "electron"),
    ("ELECTRON_BUILDER_CACHE", "electron-builder"),
    ("WRANGLER_LOG_PATH", "wrangler-logs"),
    ("GOLANGCI_LINT_CACHE", "golangci-lint"),
    ("KUBECACHEDIR", "kube"),
    ("ANSIBLE_LOCAL_TEMP", "ansible-tmp"),
];

/// Switches for tools that otherwise write outside their caches.
const SWITCHES: &[(&str, &str)] = &[
    // Dart 3.13 and later create no `~/.dart-tool` with it. Earlier ones need
    // the directory (`sandbox::package_caches`).
    ("DASH__SUPPRESS_ANALYTICS", "true"),
    // Flutter then opens no lock file in its SDK, where a stage cannot write.
    ("FLUTTER_ALREADY_LOCKED", "true"),
];

/// Variables macOS alone needs: on Linux `XDG_CACHE_HOME` moves the cache.
const MACOS_ROOT_PATHS: &[(&str, &str)] = &[
    // node-gyp 11.2, bundled with npm 11.5, reads only this name; npm 11
    // warns about it.
    ("npm_config_devdir", "node-gyp"),
    ("RUSTLER_PRECOMPILED_GLOBAL_CACHE_PATH", "rustler"),
];

/// A variable set only while the host has nothing at `host`.
struct WhenAbsent {
    name: &'static str,
    /// The directory below the root.
    child: &'static str,
    /// Below HOME: what the redirect would hide from the tool.
    host: &'static str,
}

const fn when_absent(name: &'static str, child: &'static str, host: &'static str) -> WhenAbsent {
    WhenAbsent { name, child, host }
}

/// Installed browsers and tools, and configuration, that a redirect would
/// hide. An existing host directory stays in use, read-only.
const WHEN_ABSENT: &[WhenAbsent] = &[
    when_absent("PUPPETEER_CACHE_DIR", "puppeteer", ".cache/puppeteer"),
    when_absent("SE_CACHE_PATH", "selenium", ".cache/selenium"),
    when_absent("MIX_HOME", "mix", ".mix"),
    // HEX_HOME also moves this file, which holds repositories and keys.
    when_absent("HEX_HOME", "hex", ".hex/hex.config"),
    when_absent("ANSIBLE_HOME", "ansible", ".ansible"),
];

/// Tools whose browsers `XDG_CACHE_HOME` already moves on Linux.
const MACOS_WHEN_ABSENT: &[WhenAbsent] = &[
    when_absent(
        "PLAYWRIGHT_BROWSERS_PATH",
        "playwright",
        "Library/Caches/ms-playwright",
    ),
    when_absent("CYPRESS_CACHE_FOLDER", "cypress", "Library/Caches/Cypress"),
];

/// Host directories below HOME the tools read. Each holds packages or
/// browsers only: the parents of the gem, pub, Julia and Selenium entries
/// also hold credentials or configuration.
const SEEDS: &[&str] = &[
    ".gem/ruby",
    ".local/share/gem/ruby",
    // The Flutter SDK's own tool resolves its packages here.
    ".pub-cache/hosted",
    ".cache/puppeteer",
    ".cache/selenium/chrome",
    ".cache/selenium/chromedriver",
    ".cache/selenium/firefox",
    ".cache/selenium/geckodriver",
    ".cache/selenium/edge",
    ".cache/selenium/msedgedriver",
];

const MACOS_SEEDS: &[&str] = &["Library/Caches/ms-playwright", "Library/Caches/Cypress"];

/// What Julia reads of a depot. `servers` holds package server tokens and
/// `config` the operator's startup file.
const JULIA_DEPOT_DIRS: [&str; 5] = [
    "packages",
    "artifacts",
    "registries",
    "compiled",
    "environments",
];

/// What RubyGems and Bundler read of a gem directory. `~/.gem`, a common
/// `GEM_HOME`, also holds `credentials`.
const GEM_DIRS: [&str; 4] = ["gems", "specifications", "extensions", "bundler"];

/// Point the tools' caches below `root`, the host's packages staying readable
/// where a tool layers directories.
pub(super) fn set(env: &mut BTreeMap<String, OsString>, root: &Path, host: &Seeding) {
    set_for(env, root, host, cfg!(target_os = "macos"));
}

fn set_for(env: &mut BTreeMap<String, OsString>, root: &Path, host: &Seeding, macos: bool) {
    let macos_paths = if macos { MACOS_ROOT_PATHS } else { &[] };
    for (name, child) in ROOT_PATHS.iter().chain(macos_paths) {
        env.insert(name.to_string(), root.join(child).into());
    }
    for (name, value) in SWITCHES {
        env.insert(name.to_string(), value.into());
    }
    let home = home(&host.env);
    let macos_absent = if macos { MACOS_WHEN_ABSENT } else { &[] };
    for tool in WHEN_ABSENT.iter().chain(macos_absent) {
        // An unknown HOME counts as holding the directory: nothing is hidden.
        let absent = home
            .as_ref()
            .is_some_and(|home| !home.join(tool.host).exists());
        if absent {
            env.insert(tool.name.to_string(), root.join(tool.child).into());
        }
    }
    let writable = Writable::new(&[root]);
    env.insert(
        "JULIA_DEPOT_PATH".to_string(),
        julia_depots(root, host, &writable),
    );
    if let Some(path) = gem_path(host, &writable) {
        env.insert("GEM_PATH".to_string(), path);
    }
    perl(env, root);
}

/// Host directories the tools read beneath the stage's own caches.
pub(super) fn seeds(host_env: &BTreeMap<String, OsString>) -> Vec<PathBuf> {
    seeds_for(host_env, cfg!(target_os = "macos"))
}

fn seeds_for(host_env: &BTreeMap<String, OsString>, macos: bool) -> Vec<PathBuf> {
    let macos_seeds = if macos { MACOS_SEEDS } else { &[] };
    let below_home = home(host_env).into_iter().flat_map(|home| {
        SEEDS
            .iter()
            .chain(macos_seeds)
            .map(move |relative| home.join(relative))
    });
    let depots = host_depots(host_env)
        .into_iter()
        .flat_map(|depot| JULIA_DEPOT_DIRS.map(|child| depot.join(child)));
    let gems = host_gem_dirs(host_env)
        .into_iter()
        .flat_map(|gems| GEM_DIRS.map(|child| gems.join(child)));
    below_home
        .chain(depots)
        .chain(gems)
        .filter(|path| path.is_dir())
        .collect()
}

/// `JULIA_DEPOT_PATH`: the stage's depot, which receives every write, then the
/// host's for reading. The empty last entry stands for the depot bundled with
/// Julia. Julia reads package server tokens from the first depot only, so the
/// operator's do not reach the stage.
fn julia_depots(root: &Path, host: &Seeding, writable: &Writable) -> OsString {
    let mut path = root.join("julia").into_os_string();
    for depot in nameable(host_depots(&host.env), host, writable) {
        path.push(":");
        path.push(depot);
    }
    path.push(":");
    path
}

/// `GEM_PATH` for a host that relocates its gems (RVM, chruby). The empty last
/// entry stands for RubyGems' default directories. `None` without such gems:
/// unset, RubyGems searches the default directories and `GEM_HOME`.
fn gem_path(host: &Seeding, writable: &Writable) -> Option<OsString> {
    let mut path = OsString::new();
    for dir in nameable(host_gem_dirs(&host.env), host, writable) {
        path.push(dir);
        path.push(":");
    }
    (!path.is_empty()).then_some(path)
}

/// `cpanm` installs into the stage's own library, which Perl searches ahead of
/// the host's. cpanm splits its options at whitespace, so a root holding any
/// keeps cpanm's default install directory.
fn perl(env: &mut BTreeMap<String, OsString>, root: &Path) {
    let library = root.join("perl5");
    let bytes = library.as_os_str().as_encoded_bytes();
    if bytes.iter().any(u8::is_ascii_whitespace) {
        return;
    }
    let mut options = OsString::from("--local-lib=");
    options.push(&library);
    env.insert("PERL_CPANM_OPT".to_string(), options);
    env.insert("PERL5LIB".to_string(), library.join("lib/perl5").into());
}

/// The host's Julia depots: `JULIA_DEPOT_PATH`, else `~/.julia`.
fn host_depots(host_env: &BTreeMap<String, OsString>) -> Vec<PathBuf> {
    let named = absolute_entries(host_env, "JULIA_DEPOT_PATH");
    if named.is_empty() {
        return home(host_env)
            .map(|home| home.join(".julia"))
            .into_iter()
            .collect();
    }
    named
}

/// The gem directories the host names itself.
fn host_gem_dirs(host_env: &BTreeMap<String, OsString>) -> Vec<PathBuf> {
    let mut dirs = absolute_entries(host_env, "GEM_HOME");
    for dir in absolute_entries(host_env, "GEM_PATH") {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// `dirs` without those that hold a refused seed or reach the stage's root,
/// where a command could swap one for a symlink.
fn nameable<'a>(
    dirs: Vec<PathBuf>,
    host: &'a Seeding,
    writable: &'a Writable,
) -> impl Iterator<Item = PathBuf> + 'a {
    dirs.into_iter()
        .filter(|dir| host.may_name(dir) && !writable.reached_by(dir))
}

/// The absolute entries of the path list `name`.
fn absolute_entries(host_env: &BTreeMap<String, OsString>, name: &str) -> Vec<PathBuf> {
    host_env
        .get(name)
        .map(|value| std::env::split_paths(value).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|path| path.is_absolute())
        .collect()
}

fn home(host_env: &BTreeMap<String, OsString>) -> Option<PathBuf> {
    host_env
        .get("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
}

#[cfg(test)]
#[path = "scripting_tools_tests.rs"]
mod tests;
