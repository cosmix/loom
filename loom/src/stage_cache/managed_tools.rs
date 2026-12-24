//! Cache variables of the compiled and managed ecosystems whose tools ignore
//! `XDG_CACHE_HOME`: .NET, the JVM build tools, Android, Apple, Haskell,
//! OCaml, Conan, D and Bazelisk. Zig, dune, vcpkg, Mill and Bazel itself (on
//! Linux) follow `XDG_CACHE_HOME` and need nothing here.
//!
//! A variable that moves only a cache is always redirected. One that also
//! moves configuration, credentials or installed toolchains is redirected only
//! while the host has none of them ([`CONFIGURED`], [`PREINSTALLED`]), so the
//! operator's private feeds and compilers stay in use.

use super::seeding::Seeding;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// The host variables this module reads. `NUGET_PACKAGES` names a directory.
pub(super) const HOST_NAMES: &[&str] = &["NUGET_PACKAGES"];

/// Variables that move only caches and downloaded packages, with their
/// directory below the root. The Kotlin/Native compiler is one of its own
/// downloads, and it takes a write lock in `KONAN_DATA_DIR` on every run.
/// On macOS Clang's module cache is outside `XDG_CACHE_HOME`.
const CACHES: [(&str, &str); 10] = [
    ("NUGET_PACKAGES", "nuget/packages"),
    ("NUGET_HTTP_CACHE_PATH", "nuget/http"),
    ("NUGET_PLUGINS_CACHE_PATH", "nuget/plugins"),
    ("NUGET_SCRATCH", "nuget/scratch"),
    ("KONAN_DATA_DIR", "konan"),
    ("COURSIER_CACHE", "coursier/v1"),
    ("COURSIER_ARCHIVE_CACHE", "coursier/arc"),
    ("CP_CACHE_DIR", "cocoapods/cache"),
    ("CLANG_MODULE_CACHE_PATH", "clang-modules"),
    ("SWIFTPM_MODULECACHE_OVERRIDE", "clang-modules"),
];

/// A variable that moves more than a cache.
struct Home {
    name: &'static str,
    child: &'static str,
    /// The tool's directories below `HOME`; the variable is redirected while
    /// none exists.
    host: &'static [&'static str],
}

/// Tools whose one directory holds packages next to configuration, signing
/// keys, credentials or compilers.
const CONFIGURED: [Home; 6] = [
    Home {
        name: "ANDROID_USER_HOME",
        child: "android",
        host: &[".android"],
    },
    Home {
        name: "CABAL_DIR",
        child: "cabal",
        host: &[".cabal", ".config/cabal"],
    },
    Home {
        name: "STACK_ROOT",
        child: "stack",
        host: &[".stack"],
    },
    Home {
        name: "OPAMROOT",
        child: "opam",
        host: &[".opam"],
    },
    Home {
        name: "CONAN_HOME",
        child: "conan",
        host: &[".conan2"],
    },
    Home {
        name: "DUB_HOME",
        child: "dub",
        host: &[".dub"],
    },
];

/// Wrappers that run a distribution they downloaded earlier: with one on the
/// host they work without writing, and an empty directory would break that.
const PREINSTALLED: [Home; 2] = [
    Home {
        name: "MAVEN_USER_HOME",
        child: "maven-wrapper",
        host: &[MAVEN_DISTRIBUTIONS],
    },
    // Linux: Bazelisk follows `XDG_CACHE_HOME`, which is redirected already.
    Home {
        name: "BAZELISK_HOME",
        child: "bazelisk",
        host: &["Library/Caches/bazelisk"],
    },
];

/// Where `mvnw` keeps the Maven distributions it downloads.
const MAVEN_DISTRIBUTIONS: &str = ".m2/wrapper/dists";

/// Holds the marker file of NuGet's one-time migration. Without it the first
/// `dotnet` command takes a named mutex, whose file .NET puts below `HOME`.
const NUGET_MIGRATIONS: &str = ".local/share/NuGet/Migrations";

/// The one package source of the user configuration NuGet writes by itself.
const NUGET_DEFAULT_SOURCE: &str = "https://api.nuget.org/v3/index.json";

/// The CocoaPods spec repositories every install shares; any other one was
/// added by the operator.
const PUBLIC_POD_REPOS: [&str; 2] = ["trunk", "master"];

/// Insert the variables of this module's tools, their directories below
/// `root` and the host's NuGet packages as a read-only fallback.
pub(super) fn set(env: &mut BTreeMap<String, OsString>, root: &Path, host: &Seeding) {
    let mut below = |name: &str, child: &str| {
        env.insert(name.to_string(), root.join(child).into_os_string());
    };
    for (name, child) in CACHES {
        below(name, child);
    }
    let home = absolute(&host.env, "HOME");
    let absent = |paths: &[&str]| {
        home.as_ref()
            .is_none_or(|home| paths.iter().all(|path| !home.join(path).exists()))
    };
    for tool in CONFIGURED.iter().chain(&PREINSTALLED) {
        if absent(tool.host) {
            below(tool.name, tool.child);
        }
    }
    if home.as_deref().is_none_or(only_public_pod_repos) {
        below("CP_REPOS_DIR", "cocoapods/repos");
    }
    if home.as_deref().is_none_or(default_nuget_config) {
        below("DOTNET_CLI_HOME", "dotnet");
    }
    let packages = nuget_packages(&host.env).filter(|packages| host.may_name(packages));
    if let Some(seed) = packages.and_then(|packages| packages.canonicalize().ok()) {
        env.insert("NUGET_FALLBACK_PACKAGES".into(), seed.into_os_string());
    }
    let sbt = root.join("sbt");
    if let Some(options) = sbt_options(root, &sbt, &sbt.join("tmp")) {
        env.insert("SBT_OPTS".into(), options);
    }
}

/// The existing host directories these tools read: the NuGet packages named in
/// `NUGET_FALLBACK_PACKAGES`, the Maven distributions of `mvnw` and NuGet's
/// migration marker. None holds a credential.
pub(super) fn seeds(host_env: &BTreeMap<String, OsString>) -> Vec<PathBuf> {
    let below_home = absolute(host_env, "HOME")
        .into_iter()
        .flat_map(|home| [MAVEN_DISTRIBUTIONS, NUGET_MIGRATIONS].map(|path| home.join(path)));
    nuget_packages(host_env)
        .into_iter()
        .chain(below_home.filter(|path| path.is_dir()))
        .collect()
}

/// The host's NuGet packages directory. NuGet fails on a fallback folder that
/// does not exist and splits the variable, which holds the resolved path, at `;`.
fn nuget_packages(host_env: &BTreeMap<String, OsString>) -> Option<PathBuf> {
    let packages = absolute(host_env, "NUGET_PACKAGES")
        .or_else(|| absolute(host_env, "HOME").map(|home| home.join(".nuget/packages")))?;
    let resolved = packages.canonicalize().ok().filter(|path| path.is_dir())?;
    (!resolved.as_os_str().as_encoded_bytes().contains(&b';')).then_some(packages)
}

/// `SBT_OPTS` with sbt's boot, Ivy, dependency and compiler caches below the
/// `root`, the task results sbt 2 stores (those of tests included) below
/// `results`, and `tmp`, an existing directory, for the JVM's temporary files.
/// `sbt.global.base` stays: it holds the operator's plugins and credentials.
/// sbt creates its boot socket below `java.io.tmpdir`, which the JVM fixes at
/// `/tmp` on Linux whatever `TMPDIR` says; `forcestart` lets it go on when the
/// socket cannot be bound (the path is too long for one). The host's own
/// `SBT_OPTS` is never read: it can carry proxy passwords. The sbt script
/// splits the value at whitespace, so a path holding any sets nothing.
pub(super) fn sbt_options(root: &Path, results: &Path, tmp: &Path) -> Option<OsString> {
    let sbt = root.join("sbt");
    let properties = [
        ("sbt.boot.directory", sbt.join("boot")),
        ("sbt.ivy.home", sbt.join("ivy")),
        ("sbt.dependency.base", sbt.join("dependency")),
        ("sbt.global.zinc", sbt.join("zinc")),
        ("sbt.global.staging", sbt.join("staging")),
        ("sbt.global.localcache", results.join("localcache")),
        ("java.io.tmpdir", tmp.to_path_buf()),
    ];
    let mut options = OsString::from("-Dsbt.server.forcestart=true");
    for (property, path) in properties {
        let bytes = path.as_os_str().as_encoded_bytes();
        if bytes.iter().any(u8::is_ascii_whitespace) {
            return None;
        }
        options.push(format!(" -D{property}="));
        options.push(path);
    }
    Some(options)
}

/// Whether the user-level NuGet configuration below `home` is absent or the
/// one NuGet writes by itself, and no credential provider is installed.
/// `DOTNET_CLI_HOME` also moves that file and the plugin directory, so a private
/// feed would be lost or answer 401.
fn default_nuget_config(home: &Path) -> bool {
    let nuget = home.join(".nuget/NuGet");
    let configured = [
        home.join(".nuget/config"),
        nuget.join("config"),
        home.join(".nuget/plugins"),
    ];
    if configured.iter().any(|path| path.exists()) {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(&nuget) else {
        return !nuget.exists();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("config"))
        })
        .all(|path| {
            std::fs::read_to_string(path).is_ok_and(|text| {
                text.matches("<add").count() == 1 && text.contains(NUGET_DEFAULT_SOURCE)
            })
        })
}

/// Whether `home` holds no CocoaPods spec repository the operator added. The
/// public one is written on every install and is downloaded again.
fn only_public_pod_repos(home: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(home.join(".cocoapods/repos")) else {
        return true;
    };
    entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .all(|entry| {
            PUBLIC_POD_REPOS
                .iter()
                .any(|name| entry.file_name() == OsStr::new(name))
        })
}

/// The named variable as an absolute path; unset, empty or relative is `None`.
fn absolute(host_env: &BTreeMap<String, OsString>, name: &str) -> Option<PathBuf> {
    host_env
        .get(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

#[cfg(test)]
#[path = "managed_tools_tests.rs"]
mod tests;
