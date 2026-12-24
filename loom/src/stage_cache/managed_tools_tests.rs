//! The managed ecosystems' variables: what is always redirected, what gives
//! way to the operator's configuration, and the read-only NuGet fallback.

use super::*;
use crate::stage_cache::tests::{temp, var};
use crate::stage_cache::{host_env_from, seed_read_roots, Consumer, StageCache};

const DEFAULT_NUGET_CONFIG: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<configuration>
  <packageSources>
    <add key="nuget.org" value="https://api.nuget.org/v3/index.json" protocolVersion="3" />
  </packageSources>
</configuration>"#;

const CONSUMERS: [Consumer; 3] = [Consumer::Session, Consumer::Worker, Consumer::HostJob];

struct Host {
    _dirs: Vec<tempfile::TempDir>,
    home: PathBuf,
    tree: PathBuf,
    cache: StageCache,
}

impl Host {
    fn new() -> Host {
        let ((repo_dir, repo), (home_dir, home), (tree_dir, tree)) = (temp(), temp(), temp());
        let cache = StageCache::resolve(&repo, "alpha", &home, None).unwrap();
        Host {
            _dirs: vec![repo_dir, home_dir, tree_dir],
            home,
            tree,
            cache,
        }
    }

    fn mkdir(&self, relative: &str) -> PathBuf {
        let path = self.home.join(relative);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.home.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn host_env(&self, extra: &[(&str, &Path)]) -> BTreeMap<String, OsString> {
        let vars = [("HOME", self.home.as_path())];
        let vars = vars.iter().chain(extra);
        host_env_from(vars.map(|(name, path)| ((*name).into(), path.as_os_str().to_owned())))
    }

    fn env(&self, consumer: Consumer) -> BTreeMap<String, OsString> {
        let host = self.host_env(&[]);
        self.cache.environment(consumer, &self.tree, &host, None)
    }

    fn below(&self, child: &str) -> Option<String> {
        Some(self.cache.root().join(child).display().to_string())
    }
}

/// Each cache-only variable names its directory for every consumer, whatever
/// the host already has.
#[test]
fn cache_only_variables_are_below_the_root_for_every_consumer() {
    let host = Host::new();
    for existing in [".konan", ".nuget/packages", ".cache/coursier"] {
        host.mkdir(existing);
    }
    for consumer in CONSUMERS {
        let env = host.env(consumer);
        for (name, child) in CACHES {
            assert_eq!(var(&env, name), host.below(child), "{consumer:?} {name}");
        }
    }
}

#[test]
fn a_tool_without_a_host_directory_is_redirected() {
    let host = Host::new();
    let env = host.env(Consumer::Session);
    for tool in CONFIGURED.iter().chain(&PREINSTALLED) {
        assert_eq!(
            var(&env, tool.name),
            host.below(tool.child),
            "{}",
            tool.name
        );
    }
    assert_eq!(var(&env, "DOTNET_CLI_HOME"), host.below("dotnet"));
    assert_eq!(var(&env, "CP_REPOS_DIR"), host.below("cocoapods/repos"));
    let entries = std::fs::read_dir(&host.home).unwrap().count();
    assert_eq!(entries, 0, "naming a directory creates nothing");
}

/// A directory that also holds configuration or toolchains stays in use.
#[test]
fn a_configured_host_directory_is_kept() {
    for tool in &CONFIGURED {
        for existing in tool.host {
            let host = Host::new();
            host.mkdir(existing);
            for consumer in [Consumer::Session, Consumer::Worker] {
                assert_eq!(var(&host.env(consumer), tool.name), None, "{existing}");
            }
        }
    }
}

/// `mvnw` runs a distribution the host already has: no redirect, and the
/// distributions are readable in a confined command.
#[test]
fn downloaded_maven_distributions_are_kept_and_readable() {
    let host = Host::new();
    let distributions = host.mkdir(".m2/wrapper/dists");
    for consumer in CONSUMERS {
        assert_eq!(var(&host.env(consumer), "MAVEN_USER_HOME"), None);
    }
    let roots = seed_read_roots(&host.host_env(&[]), &[]);
    assert_eq!(roots, vec![distributions]);
}

#[test]
fn dotnet_home_moves_only_without_an_operator_nuget_configuration() {
    let private = DEFAULT_NUGET_CONFIG.replace(
        "</packageSources>",
        "<add key=\"corp\" value=\"https://nuget.example/index.json\" /></packageSources>",
    );
    let elsewhere = DEFAULT_NUGET_CONFIG.replace("api.nuget.org", "nuget.example");
    let cases = [
        (".nuget/NuGet/NuGet.Config", DEFAULT_NUGET_CONFIG, true),
        (".nuget/NuGet/NuGet.Config", private.as_str(), false),
        (".nuget/NuGet/nuget.config", elsewhere.as_str(), false),
        (".nuget/config/corp.Config", DEFAULT_NUGET_CONFIG, false),
        (
            ".nuget/NuGet/config/corp.config",
            DEFAULT_NUGET_CONFIG,
            false,
        ),
    ];
    for (path, content, moves) in cases {
        let host = Host::new();
        host.write(path, content);
        let expected = host.below("dotnet").filter(|_| moves);
        let session = var(&host.env(Consumer::Session), "DOTNET_CLI_HOME");
        assert_eq!(session, expected, "{path}: {content}");
    }
}

/// `DOTNET_CLI_HOME` moves `.nuget/plugins` too, where NuGet looks for the
/// credential providers of private feeds.
#[test]
fn an_installed_credential_provider_keeps_the_dotnet_home() {
    let host = Host::new();
    host.write(".nuget/NuGet/NuGet.Config", DEFAULT_NUGET_CONFIG);
    host.mkdir(".nuget/plugins/netcore/CredentialProvider.Corp");
    let session = var(&host.env(Consumer::Session), "DOTNET_CLI_HOME");
    assert_eq!(session, None);
}

#[test]
fn a_private_pod_repository_keeps_the_host_repositories() {
    let host = Host::new();
    host.mkdir(".cocoapods/repos/trunk");
    let public = var(&host.env(Consumer::Session), "CP_REPOS_DIR");
    assert_eq!(public, host.below("cocoapods/repos"));
    host.mkdir(".cocoapods/repos/corp-specs");
    assert_eq!(var(&host.env(Consumer::Session), "CP_REPOS_DIR"), None);
}

/// The host's packages are a read-only fallback, named by the path the read
/// root grants; the directory that holds `NuGet.Config` is never granted.
#[test]
fn host_nuget_packages_are_a_read_only_fallback() {
    let host = Host::new();
    let name = "NUGET_FALLBACK_PACKAGES";
    assert_eq!(var(&host.env(Consumer::Session), name), None);
    host.write(".nuget/NuGet/NuGet.Config", DEFAULT_NUGET_CONFIG);
    let packages = host.mkdir(".nuget/packages");
    let migrations = host.mkdir(NUGET_MIGRATIONS);
    for consumer in CONSUMERS {
        let fallback = var(&host.env(consumer), name);
        assert_eq!(fallback, Some(packages.display().to_string()));
    }
    let roots = seed_read_roots(&host.host_env(&[]), &[]);
    assert_eq!(roots, vec![packages, migrations]);
}

#[test]
fn a_relocated_nuget_folder_is_the_fallback_by_its_canonical_path() {
    let host = Host::new();
    host.mkdir(".nuget/packages");
    let real = host.mkdir("data/nuget");
    let link = host.home.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let vars = host.host_env(&[("NUGET_PACKAGES", &link)]);
    let env = host
        .cache
        .environment(Consumer::HostJob, &host.tree, &vars, None);
    let expected = Some(real.display().to_string());
    assert_eq!(var(&env, "NUGET_FALLBACK_PACKAGES"), expected);
    assert_eq!(seed_read_roots(&vars, &[]), vec![real]);
}

/// A fallback a confined command could replace, or one NuGet would split in
/// two, is neither named nor granted.
#[test]
fn an_unsafe_nuget_fallback_is_neither_named_nor_granted() {
    let host = Host::new();
    let planted = host.tree.join("nuget");
    std::fs::create_dir_all(&planted).unwrap();
    let split = host.mkdir("a;b");
    for packages in [&planted, &split] {
        let vars = host.host_env(&[("NUGET_PACKAGES", packages)]);
        let env = host
            .cache
            .environment(Consumer::HostJob, &host.tree, &vars, None);
        assert_eq!(var(&env, "NUGET_FALLBACK_PACKAGES"), None, "{packages:?}");
        assert_eq!(var(&env, "NUGET_PACKAGES"), host.below("nuget/packages"));
        let roots = seed_read_roots(&vars, &[host.tree.as_path()]);
        assert_eq!(roots, Vec::<PathBuf>::new(), "{packages:?}");
    }
}

/// A session's own `NUGET_PACKAGES` lies in the stage root: a loom started
/// there falls back to the default host folder and keeps the other seeds.
#[test]
fn a_location_inside_the_stage_root_gives_way_to_the_default_one() {
    let host = Host::new();
    let packages = host.mkdir(".nuget/packages");
    let distributions = host.mkdir(".m2/wrapper/dists");
    let own = host.cache.root().join("nuget/packages");
    std::fs::create_dir_all(&own).unwrap();
    let vars = host.host_env(&[("NUGET_PACKAGES", &own)]);
    let env = host
        .cache
        .environment(Consumer::Worker, &host.tree, &vars, None);
    let fallback = var(&env, "NUGET_FALLBACK_PACKAGES");
    assert_eq!(fallback, Some(packages.display().to_string()));
    assert_eq!(var(&env, "MAVEN_USER_HOME"), None);
    let roots = seed_read_roots(&vars, &[host.cache.root()]);
    assert_eq!(roots, vec![packages, distributions]);
}

/// sbt's caches move, its global base (plugins, credentials) does not, and
/// every option is one word.
#[test]
fn sbt_options_name_only_directories_below_the_root() {
    let host = Host::new();
    let options = var(&host.env(Consumer::Session), "SBT_OPTS").unwrap();
    let root = host.cache.root().join("sbt").display().to_string();
    for option in options.split_whitespace() {
        let (property, value) = option.split_once('=').unwrap();
        assert_ne!(property, "-Dsbt.global.base");
        let moved = value.starts_with(&root);
        assert!(
            moved || option == "-Dsbt.server.forcestart=true",
            "{option}"
        );
    }
    assert!(options.contains(&format!("-Dsbt.boot.directory={root}/boot")));
    let (plain, spaced) = (Path::new("/cache"), Path::new("/cache dir"));
    assert_eq!(sbt_options(spaced, plain, plain), None);
    assert_eq!(sbt_options(plain, plain, spaced), None);
}

/// No value of a host variable that can carry a secret reaches a consumer.
#[test]
fn host_options_that_can_hold_a_secret_are_never_read() {
    let host = Host::new();
    let mut vars = host.host_env(&[]);
    for name in ["SBT_OPTS", "NUGET_AUTH_TOKEN", "COURSIER_CREDENTIALS"] {
        let read = host_env_from([(name.into(), "secret".into())]);
        assert!(read.is_empty(), "{name}");
        vars.insert(name.into(), "secret".into());
    }
    let env = host
        .cache
        .environment(Consumer::Session, &host.tree, &vars, None);
    let leaked = env.values().any(|v| v.to_string_lossy().contains("secret"));
    assert!(!leaked, "{env:?}");
}
