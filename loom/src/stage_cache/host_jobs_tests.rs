//! What a host job, which decides whether a stage passes, takes from the root
//! the stage's session writes.

use super::*;
use crate::process::sandbox_probe::skip_unless;
use crate::stage_cache::tests::{host, temp, var};
use crate::stage_cache::{Consumer, StageCache};
use std::path::PathBuf;
use std::process::Command;

struct Job {
    _dirs: Vec<tempfile::TempDir>,
    home: PathBuf,
    /// The directory only the command reaches.
    private: PathBuf,
    cache: StageCache,
}

impl Job {
    fn new() -> Job {
        let ((repo_dir, repo), (home_dir, home)) = (temp(), temp());
        let (private_dir, private) = temp();
        let cache = StageCache::resolve(&repo, "alpha", &home, None)
            .unwrap()
            .with_socket_dir(&private);
        cache.ensure().unwrap();
        Job {
            _dirs: vec![repo_dir, home_dir, private_dir],
            home,
            private,
            cache,
        }
    }

    fn env_with(&self, host_env: &BTreeMap<String, OsString>) -> BTreeMap<String, OsString> {
        let tree = Path::new("/tree");
        self.cache
            .environment(Consumer::HostJob, tree, host_env, None)
    }

    fn env(&self) -> BTreeMap<String, OsString> {
        self.env_with(&host(&self.home, &[]))
    }

    fn plant(&self, relative: &str, content: &str) {
        let path = self.cache.root().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    /// Whether `program args` succeeds with a host job's variables; `None`
    /// without the program.
    fn succeeds(&self, test: &str, program: &str, args: &[&str]) -> Option<bool> {
        let found = which::which(program);
        if skip_unless(found.is_ok(), test, &format!("{program} is not installed")) {
            return None;
        }
        let output = Command::new(found.unwrap())
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .envs(self.env())
            .output()
            .unwrap();
        Some(output.status.success())
    }
}

/// The forgery the review found: a module of the standard library's name, in
/// the directory `cpanm` installs to, that ends the program with success.
#[test]
fn a_planted_perl_module_does_not_pass_a_failing_test() {
    let job = Job::new();
    job.plant(
        "perl5/lib/perl5/Test/More.pm",
        "package Test::More; exit 0; 1;",
    );
    let failing = "use Test::More tests => 1; ok(0);";
    let name = "a_planted_perl_module_does_not_pass_a_failing_test";
    if let Some(passed) = job.succeeds(name, "perl", &["-e", failing]) {
        assert!(!passed, "the planted module was loaded");
    }
}

/// RubyGems loads `rubygems_plugin.rb` of every gem on its path, and a newer
/// gem wins over a default library of the same name.
#[test]
fn a_planted_gem_does_not_pass_a_failing_test() {
    let job = Job::new();
    job.plant("gems/gems/json-99.0.0/lib/json.rb", "exit 0");
    job.plant(
        "gems/specifications/json-99.0.0.gemspec",
        "Gem::Specification.new do |s|\n  s.name = 'json'\n  s.version = '99.0.0'\n  \
         s.summary = 's'\n  s.authors = ['a']\n  s.files = ['lib/json.rb']\nend\n",
    );
    let name = "a_planted_gem_does_not_pass_a_failing_test";
    if let Some(passed) = job.succeeds(name, "ruby", &["-e", "require 'json'; exit 1"]) {
        assert!(!passed, "the planted gem was loaded");
    }
}

/// Julia runs `config/startup.jl` of its first depot, and finds a package no
/// project names in the global environment of any depot.
#[test]
fn julia_starts_from_a_private_depot_and_ignores_global_environments() {
    let job = Job::new();
    let env = job.env();
    let depots: Vec<_> = std::env::split_paths(&env["JULIA_DEPOT_PATH"]).collect();
    assert!(depots[0].starts_with(&job.private), "{depots:?}");
    assert_eq!(depots[1], job.cache.root().join("julia"));
    assert_eq!(var(&env, "JULIA_LOAD_PATH").as_deref(), Some("@:@stdlib"));
}

/// A task runner or linter that stores results would report the session's.
#[test]
fn stored_results_are_never_replayed() {
    let job = Job::new();
    let env = job.env();
    for (name, value) in [
        ("TURBO_FORCE", "true"),
        ("NX_SKIP_NX_CACHE", "true"),
        ("DUNE_CACHE", "disabled"),
    ] {
        assert_eq!(var(&env, name).as_deref(), Some(value), "{name}");
    }
    let gradle = var(&env, "GRADLE_OPTS").unwrap();
    assert!(gradle.contains("-Dorg.gradle.caching=false"), "{gradle}");
    let sbt = var(&env, "SBT_OPTS").unwrap();
    let private = format!("-Dsbt.global.localcache={}/", job.private.display());
    assert!(sbt.contains(&private), "{sbt}");
}

/// A host job cannot read the operator's configuration below `HOME`, so a home
/// that holds one is set whether or not the host has it, to a directory of the
/// command's own when the tool runs what it finds there. `mix` keeps the host's
/// archives, which a host job can read.
#[test]
fn tool_homes_are_set_in_spite_of_the_hosts_configuration() {
    let job = Job::new();
    let bare = job.env();
    for dir in [
        ".cabal",
        ".stack",
        ".opam",
        ".conan2",
        ".dub",
        ".android",
        ".ansible",
        ".mix",
        ".nuget/plugins",
        ".cocoapods/repos/corp",
        ".hex/hex.config",
    ] {
        std::fs::create_dir_all(job.home.join(dir)).unwrap();
    }
    let configured = job.env();
    for (name, child) in PRIVATE {
        let expected = job.private.join("loom-tools").join(child);
        for env in [&bare, &configured] {
            assert_eq!(env.get(name), Some(&expected.clone().into()), "{name}");
        }
    }
    for (name, child) in SHARED_HOMES {
        let expected = job.cache.root().join(child);
        for env in [&bare, &configured] {
            assert_eq!(env.get(name), Some(&expected.clone().into()), "{name}");
        }
    }
    let mix = job.private.join("loom-tools/mix").display().to_string();
    assert_eq!(var(&bare, "MIX_HOME"), Some(mix));
    assert_eq!(var(&configured, "MIX_HOME"), None);
}

/// Without a directory of its own a job gets no variable that would need it,
/// rather than the shared one.
#[test]
fn without_a_private_directory_the_private_variables_are_left_out() {
    let ((_r, repo), (_h, home)) = (temp(), temp());
    let cache = StageCache::resolve(&repo, "alpha", &home, None).unwrap();
    let host_env = host(&home, &[]);
    let env = cache.environment(Consumer::HostJob, Path::new("/tree"), &host_env, None);
    let names = PRIVATE.map(|(name, _)| name);
    for name in names
        .iter()
        .chain(&["MIX_HOME", "SBT_OPTS", "JULIA_DEPOT_PATH"])
    {
        assert_eq!(var(&env, name), None, "{name}");
    }
    assert!(env.contains_key("GOCACHE"));
}

/// Every variable that names the shared root, reviewed: a download cache or
/// store whose entries the build names itself. A new variable fails here until
/// `host_jobs` decides on it.
const SHARED: &[&str] = &[
    "ANDROID_USER_HOME",
    "BAZELISK_HOME",
    "BUN_INSTALL_CACHE_DIR",
    "BUNDLE_USER_CACHE",
    "CCACHE_DIR",
    "CLANG_MODULE_CACHE_PATH",
    "COMPOSER_CACHE_DIR",
    "CONDA_ENVS_PATH",
    "CONDA_PKGS_DIRS",
    "COURSIER_ARCHIVE_CACHE",
    "COURSIER_CACHE",
    "CP_CACHE_DIR",
    "CP_REPOS_DIR",
    "CYPRESS_CACHE_FOLDER",
    "DENO_DIR",
    "ELECTRON_BUILDER_CACHE",
    "ELIXIR_MAKE_CACHE_DIR",
    "GOCACHE",
    "GOMODCACHE",
    "GRADLE_USER_HOME",
    "HATCH_CACHE_DIR",
    "HATCH_DATA_DIR",
    "HEX_HOME",
    "JULIA_DEPOT_PATH",
    "KONAN_DATA_DIR",
    "KUBECACHEDIR",
    "MAVEN_OPTS",
    "MAVEN_USER_HOME",
    "MIX_INSTALL_DIR",
    "NUGET_HTTP_CACHE_PATH",
    "NUGET_PACKAGES",
    "NUGET_PLUGINS_CACHE_PATH",
    "NUGET_SCRATCH",
    "PDM_CACHE_DIR",
    "PDM_LOG_DIR",
    "PERL_CPANM_HOME",
    "PIPENV_CACHE_DIR",
    "PIP_CACHE_DIR",
    "PLAYWRIGHT_BROWSERS_PATH",
    "POETRY_CACHE_DIR",
    "PUB_CACHE",
    "PUPPETEER_CACHE_DIR",
    "REBAR_CACHE_DIR",
    "RUSTLER_PRECOMPILED_GLOBAL_CACHE_PATH",
    "SBT_OPTS",
    "SCCACHE_DIR",
    "SE_CACHE_PATH",
    "SWIFTPM_MODULECACHE_OVERRIDE",
    "TURBO_CACHE_DIR",
    "UV_CACHE_DIR",
    "WORKON_HOME",
    "WRANGLER_LOG_PATH",
    "XDG_CACHE_HOME",
    "YARN_CACHE_FOLDER",
    "YARN_GLOBAL_FOLDER",
    "electron_config_cache",
    "npm_config_cache",
    "npm_config_devdir",
    "npm_config_store_dir",
    "npm_package_config_node_gyp_devdir",
];

#[test]
fn a_host_job_takes_only_the_reviewed_variables_from_the_shared_root() {
    let job = Job::new();
    let root = job.cache.root().display().to_string();
    let unreviewed: Vec<_> = job
        .env()
        .into_iter()
        .filter(|(_, value)| value.to_string_lossy().contains(&root))
        .map(|(name, _)| name)
        .filter(|name| !SHARED.contains(&name.as_str()))
        .collect();
    assert!(unreviewed.is_empty(), "{unreviewed:?}");
}
