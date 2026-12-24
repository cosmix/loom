use super::*;
use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::symlink;
use tempfile::TempDir;

thread_local! {
    static VARIABLES: RefCell<Vec<(&'static str, OsString)>> = const { RefCell::new(Vec::new()) };
}

/// The tool home variables this thread's launches read, until dropped.
pub(crate) struct HostVariables;

impl HostVariables {
    pub(crate) fn set(variables: &[(&'static str, &Path)]) -> Self {
        let owned = variables.iter().map(|(name, value)| (*name, value.into()));
        VARIABLES.set(owned.collect());
        Self
    }

    pub(super) fn get(name: &str) -> Option<OsString> {
        VARIABLES.with_borrow(|all| Some(all.iter().find(|(key, _)| *key == name)?.1.clone()))
    }
}

impl Drop for HostVariables {
    fn drop(&mut self) {
        VARIABLES.set(Vec::new());
    }
}

/// A canonical scratch host: a home, a repository and a scratch root.
struct Host {
    _temp: TempDir,
    base: PathBuf,
}

impl Host {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let base = temp.path().canonicalize().unwrap();
        for dir in ["home", "work/repo", "scratch"] {
            fs::create_dir_all(base.join(dir)).unwrap();
        }
        Self { _temp: temp, base }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.base.join(relative)
    }

    fn relocated(&self, variable: &'static str, value: &Path) -> RelocatedHomes {
        let _variables = HostVariables::set(&[(variable, value)]);
        relocated_homes(
            &self.path("home"),
            &self.path("work/repo"),
            &self.path("scratch"),
        )
    }
}

const NEEDED: [&str; 4] = [
    ".cargo/registry",
    ".cargo/git",
    ".rustup/update-hashes",
    ".rustup/tmp",
];

#[test]
fn the_directories_the_tools_need_are_created_and_nothing_else() {
    for (has_homes, installed) in [(true, false), (false, true), (true, true)] {
        let home = TempDir::new().unwrap();
        if has_homes {
            fs::create_dir(home.path().join(".cargo")).unwrap();
            fs::create_dir(home.path().join(".rustup")).unwrap();
        }

        for _ in 0..2 {
            let errors =
                ensure_cargo_cache_dirs(home.path(), &RelocatedHomes::default(), |_| installed);
            assert!(errors.is_empty(), "{errors:?}");
        }

        for dir in NEEDED {
            assert!(home.path().join(dir).is_dir(), "{dir}");
            assert!(PACKAGE_MANAGER_CACHE_WRITE_PATHS.contains(&format!("~/{dir}").as_str()));
        }
        for tool_home in [".cargo", ".rustup"] {
            let entries = fs::read_dir(home.path().join(tool_home)).unwrap().count();
            assert_eq!(entries, 2, "{tool_home}: cargo's lock files are files");
        }
    }
}

#[test]
fn a_tool_the_host_does_not_use_gets_no_directory() {
    let home = TempDir::new().unwrap();
    ensure_cargo_cache_dirs(home.path(), &RelocatedHomes::default(), |_| false);
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);

    ensure_cargo_cache_dirs(home.path(), &RelocatedHomes::default(), |p| p == "cargo");
    assert!(home.path().join(".cargo/git").is_dir());
    assert!(!home.path().join(".rustup").exists());
}

#[test]
fn a_directory_that_cannot_be_created_is_reported_and_the_rest_are_created() {
    let home = TempDir::new().unwrap();
    fs::write(home.path().join(".cargo"), "").unwrap();

    let errors = ensure_cargo_cache_dirs(home.path(), &RelocatedHomes::default(), |_| true);

    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(home.path().join(".rustup/update-hashes").is_dir());
}

#[test]
fn a_relocated_home_gets_the_same_entries_and_only_those() {
    let host = Host::new();
    let cargo = host.path("opt/cargo");
    let homes = host.relocated("CARGO_HOME", &cargo);

    let mut config = crate::sandbox::merge_config(
        &Default::default(),
        &Default::default(),
        crate::models::stage::StageType::Standard,
        &Default::default(),
    );
    config.filesystem.allow_write.clear();
    homes.apply(&mut config);

    let below = |names: &[&str]| -> Vec<String> {
        let path = |name| cargo.join(name).display().to_string();
        names.iter().map(path).collect()
    };
    assert_eq!(
        config.filesystem.allow_write,
        below(&[
            "registry",
            "git",
            ".package-cache",
            ".package-cache-mutate",
            ".global-cache"
        ])
    );
    for credentials in below(&["credentials.toml", "credentials"]) {
        let deny = format!("/{credentials}");
        assert!(config.filesystem.deny_read.contains(&deny), "{deny}");
    }
    assert_eq!(
        homes.wrapper_exports(),
        format!("    CARGO_HOME={} \\\n", cargo.display())
    );
    assert!(ensure_cargo_cache_dirs(&host.path("home"), &homes, |p| p == "cargo").is_empty());
    assert!(cargo.join("registry").is_dir() && cargo.join("git").is_dir());
    assert!(!host.path("home/.cargo").exists());
}

#[test]
fn a_host_whose_homes_are_relocated_gets_no_default_home() {
    let host = Host::new();
    let (cargo, rustup) = (host.path("opt/cargo"), host.path("opt/rustup"));
    let _variables = HostVariables::set(&[("CARGO_HOME", &cargo), ("RUSTUP_HOME", &rustup)]);
    let home = host.path("home");
    let homes = relocated_homes(&home, &host.path("work/repo"), &host.path("scratch"));

    let errors = ensure_cargo_cache_dirs(&home, &homes, |p| p == "cargo" || p == "rustup");

    assert!(errors.is_empty(), "{errors:?}");
    assert!(cargo.join("git").is_dir() && rustup.join("tmp").is_dir());
    assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
}

#[test]
fn a_relocated_rustup_home_grants_no_toolchains() {
    let host = Host::new();
    let rustup = host.path("opt/rustup");
    let granted = host.relocated("RUSTUP_HOME", &rustup).allow_write();
    let expected = ["downloads", "tmp", "update-hashes"];
    assert_eq!(
        granted,
        expected.map(|dir| rustup.join(dir).display().to_string())
    );
}

#[test]
fn a_value_naming_the_default_home_moves_nothing() {
    let host = Host::new();
    fs::create_dir(host.path("home/.cargo")).unwrap();
    symlink(host.path("home/.cargo"), host.path("link")).unwrap();
    for value in ["home/.cargo", "home/.cargo/", "link"] {
        let homes = host.relocated("CARGO_HOME", &host.path(value));
        assert!(
            homes.accepted.is_empty() && homes.refused.is_empty(),
            "{value}"
        );
    }
}

#[test]
fn a_home_that_would_widen_the_sessions_writes_is_refused() {
    let host = Host::new();
    symlink(host.path("home"), host.path("home-link")).unwrap();
    symlink(host.path("work/repo"), host.path("repo-link")).unwrap();
    let refused = [
        PathBuf::from("/"),
        PathBuf::from("relative/cargo"),
        host.path("home"),
        host.path("home-link"),
        host.path(""),
        host.path("work/repo"),
        host.path("work/repo/.cache/cargo"),
        host.path("repo-link/cargo"),
        host.path("scratch/cargo"),
        host.path("home/.claude/plugins"),
        host.path("home/.loom/cargo"),
        host.path("missing/../cargo"),
        host.path("glob-*"),
    ];
    for value in refused {
        let homes = host.relocated("CARGO_HOME", &value);
        assert_eq!(homes.refused, ["CARGO_HOME"], "{}", value.display());
        assert!(homes.allow_write().is_empty(), "{}", value.display());
        assert!(homes.wrapper_exports().is_empty(), "{}", value.display());
    }
}

/// `~/.config/git` is git's configuration, and a confined command may read
/// everything below `RUSTUP_HOME`.
#[test]
fn a_home_that_is_a_configuration_or_credential_directory_is_refused() {
    let host = Host::new();
    fs::create_dir_all(host.path("dotfiles/config")).unwrap();
    symlink(host.path("dotfiles/config"), host.path("home/.config")).unwrap();
    let moved = host.path("settings");
    for value in [
        "home/.config",
        "home/.config/git",
        "dotfiles/config",
        "settings",
        "home/.ssh",
        "home/.docker",
    ] {
        for variable in ["CARGO_HOME", "RUSTUP_HOME"] {
            let value = host.path(value);
            let _variables = HostVariables::set(&[(variable, &value), ("XDG_CONFIG_HOME", &moved)]);
            let homes = relocated_homes(
                &host.path("home"),
                &host.path("work/repo"),
                &host.path("scratch"),
            );
            assert_eq!(homes.refused, [variable], "{}", value.display());
        }
    }
    for value in ["home/.config/cargo", "home/.local/share/cargo"] {
        let homes = host.relocated("CARGO_HOME", &host.path(value));
        assert!(homes.refused.is_empty(), "{value}");
    }
}

#[test]
fn a_repository_that_is_a_cache_entry_of_the_home_is_refused() {
    let host = Host::new();
    let _variables = HostVariables::set(&[("CARGO_HOME", &host.path("work"))]);
    let repo = host.path("work/git");
    let homes = relocated_homes(&host.path("home"), &repo, &host.path("scratch"));
    assert_eq!(homes.refused, ["CARGO_HOME"]);
}

#[test]
fn a_symlinked_entry_of_a_relocated_home_is_not_granted() {
    let host = Host::new();
    let cargo = host.path("opt/cargo");
    fs::create_dir_all(&cargo).unwrap();
    symlink(host.path("home"), cargo.join("registry")).unwrap();

    let granted = host.relocated("CARGO_HOME", &cargo).allow_write();

    let entry = |name| cargo.join(name).display().to_string();
    assert!(!granted.contains(&entry("registry")), "{granted:?}");
    assert!(granted.contains(&entry("git")), "{granted:?}");
}

#[test]
fn every_entry_is_a_tilde_path_without_traversal() {
    for path in PACKAGE_MANAGER_CACHE_WRITE_PATHS {
        assert!(path.starts_with("~/"), "not a tilde path: {path}");
        assert!(!path.contains("../"), "parent traversal in: {path}");
        assert!(!path.ends_with('/'), "trailing slash in: {path}");
    }
}

#[test]
fn no_duplicates() {
    let mut seen = std::collections::HashSet::new();
    for path in PACKAGE_MANAGER_CACHE_WRITE_PATHS {
        assert!(seen.insert(path), "duplicate entry: {path}");
    }
}

#[test]
fn never_grants_a_credential_bearing_parent() {
    // These are the parents deliberately excluded (bin/lib/config live
    // there, or they are simply too broad) - this test pins that policy.
    const EXCLUDED_PARENTS: &[&str] = &[
        "~/.cargo",
        "~/.rustup",
        "~/.cache",
        "~/.local/share",
        "~/.local",
        "~",
        "~/",
        "~/.config",
        "~/.bun",
        "~/.yarn",
        "~/go",
    ];
    for parent in EXCLUDED_PARENTS {
        assert!(
            !PACKAGE_MANAGER_CACHE_WRITE_PATHS.contains(parent),
            "must not grant the whole parent dir: {parent}"
        );
    }
}

#[test]
fn never_grants_an_executable_install_directory() {
    // Section 11 ("`LOOM_BIN`, hook helpers via `LOOM_HOOK_PATH`"): a
    // package-manager grant that reaches an install directory lets a
    // session overwrite `loom`, `cargo`, `uv`, or any hook helper
    // resolved through the filtered PATH. Pins owner decision 11
    // (rustup, uv) and extends it to the other managers' bin/global
    // install directories, including the pnpm home itself — pnpm installs
    // global binaries there, not only under `<home>/store`.
    const INSTALL_DIRS: &[&str] = &[
        "~/.rustup/toolchains",
        "~/.local/share/uv",
        "~/.local/bin",
        "~/.cargo/bin",
        "~/.bun/bin",
        "~/.local/share/pnpm",
        "~/Library/pnpm",
    ];
    for install_dir in INSTALL_DIRS {
        for granted in PACKAGE_MANAGER_CACHE_WRITE_PATHS {
            assert!(
                granted != *install_dir,
                "grants the install directory itself: {install_dir}"
            );
            assert!(
                !install_dir.starts_with(&format!("{granted}/")),
                "{granted} is an ancestor of install directory {install_dir}"
            );
        }
    }
}

#[test]
fn keeps_cargo_and_rustup_and_drops_the_stage_cache_ecosystems() {
    for expected in ["~/.cargo/registry", "~/.rustup/downloads"] {
        assert!(
            PACKAGE_MANAGER_CACHE_WRITE_PATHS.contains(&expected),
            "missing cache: {expected}"
        );
    }
    for replaced in [
        "~/.bun/install/cache",
        "~/.npm",
        "~/.cache/uv",
        "~/.cache/pip",
        "~/.cache/deno",
        "~/.yarn/berry",
        "~/.local/share/pnpm/store",
        "~/go/pkg",
        "~/.cache/go-build",
    ] {
        assert!(
            !PACKAGE_MANAGER_CACHE_WRITE_PATHS.contains(&replaced),
            "the stage cache replaces {replaced}"
        );
    }
}
