//! What a host job takes from the stage cache. A host job decides whether a
//! stage passes, and the stage's session can write the whole root, so it
//! shares only caches and stores whose entries the project's own files or the
//! criterion name. Three kinds of location are kept from it:
//!
//! - where a program looks for code nobody named: a search path, a plugin
//!   directory, a startup file, a configuration that names programs;
//! - stored results, which it would report instead of running anything;
//! - tool homes that mix either of these with packages.
//!
//! The first kind is unset or replaced by an empty directory only this command
//! reaches, the second also switched off by variable where the tool has one. A
//! language whose packages are found only this way does not find the ones a
//! session installed; a criterion that needs them sets the variable itself, to
//! a directory in the tree. Provisioning uses the same private directories, so
//! what Cabal, Stack, opam, Conan, DUB or Mix install there ends with the command.
//!
//! Gradle is the exception: `GRADLE_USER_HOME` stays shared, startup scripts
//! included, because it also holds the distributions `gradlew` downloaded.

use super::managed_tools::sbt_options;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

/// Search paths, and the option that makes cpanm install into one. Unset, Ruby
/// and Perl search the host's directories; `GEM_PATH` names only those.
const UNSET: [&str; 3] = ["GEM_HOME", "PERL5LIB", "PERL_CPANM_OPT"];

/// Homes and result stores replaced by a private directory. NuGet runs the
/// credential providers below `DOTNET_CLI_HOME`, Conan its hooks and Ansible
/// its plugins; the configuration of Cabal, Stack, opam and DUB names compilers
/// and commands. Black, Pylint, RuboCop, golangci-lint and the Dart analyzer
/// store results, the first two in files that Python unpickles or did.
const PRIVATE: [(&str, &str); 13] = [
    ("DOTNET_CLI_HOME", "dotnet"),
    ("CABAL_DIR", "cabal"),
    ("STACK_ROOT", "stack"),
    ("OPAMROOT", "opam"),
    ("CONAN_HOME", "conan"),
    ("DUB_HOME", "dub"),
    ("ANSIBLE_HOME", "ansible"),
    ("ANSIBLE_LOCAL_TEMP", "ansible-tmp"),
    ("BLACK_CACHE_DIR", "black"),
    ("PYLINTHOME", "pylint"),
    ("RUBOCOP_CACHE_ROOT", "rubocop"),
    ("GOLANGCI_LINT_CACHE", "golangci-lint"),
    ("ANALYZER_STATE_LOCATION_OVERRIDE", "dart-analyzer"),
];

/// Mix loads every archive below its home at startup. The host's archives are
/// readable, so a host with a `~/.mix`, where the variable is unset, keeps it.
const MIX_HOME: (&str, &str) = ("MIX_HOME", "mix");

/// Homes the stage keeps shared, set even while the host has a configuration
/// of its own: a host job can read none below `HOME`.
const SHARED_HOMES: [(&str, &str); 3] = [
    ("ANDROID_USER_HOME", "android"),
    ("CP_REPOS_DIR", "cocoapods/repos"),
    ("HEX_HOME", "hex"),
];

/// `BOT`: every `dart` version then leaves `~/.dart-tool` alone, which a host
/// job can neither read nor create. A session does without it: Flutter would
/// record the answer for the operator's own runs.
///
/// Turborepo, Nx and Dune run their tasks instead of replaying stored results.
/// `JULIA_LOAD_PATH` is the default without `@v#.#`, the global environment
/// Julia takes from any depot.
const SWITCHES: [(&str, &str); 5] = [
    ("BOT", "true"),
    ("TURBO_FORCE", "true"),
    ("NX_SKIP_NX_CACHE", "true"),
    ("DUNE_CACHE", "disabled"),
    ("JULIA_LOAD_PATH", "@:@stdlib"),
];

/// A system property of the client JVM wins over every `gradle.properties`.
const GRADLE_NO_BUILD_CACHE: &str = " -Dorg.gradle.caching=false";

/// Restrict `env`, a session's variables for the cache at `root`, to what a
/// host job may use. `private` is an existing directory no other command
/// reaches; without one the variables that need it are left out.
pub(super) fn restrict(env: &mut BTreeMap<String, OsString>, root: &Path, private: Option<&Path>) {
    for name in UNSET {
        env.remove(name);
    }
    for (name, value) in SWITCHES {
        env.insert(name.to_string(), value.into());
    }
    for (name, child) in SHARED_HOMES {
        env.insert(name.to_string(), root.join(child).into());
    }
    if let Some(options) = env.get_mut("GRADLE_OPTS") {
        options.push(GRADLE_NO_BUILD_CACHE);
    }
    let tools = private.map(|dir| dir.join("loom-tools"));
    let mix = env.contains_key(MIX_HOME.0).then_some(MIX_HOME);
    for (name, child) in PRIVATE.into_iter().chain(mix) {
        let dir = tools.as_ref().map(|tools| tools.join(child).into());
        replace(env, name, dir);
    }
    let sbt = private
        .zip(tools.as_ref())
        .and_then(|(tmp, tools)| sbt_options(root, &tools.join("sbt"), tmp));
    replace(env, "SBT_OPTS", sbt);
    let depots = tools
        .zip(env.get("JULIA_DEPOT_PATH"))
        .map(|(tools, shared)| {
            let mut depots = tools.join("julia").into_os_string();
            depots.push(":");
            depots.push(shared);
            depots
        });
    replace(env, "JULIA_DEPOT_PATH", depots);
}

/// Set `name` to `value`, or unset it.
fn replace(env: &mut BTreeMap<String, OsString>, name: &str, value: Option<OsString>) {
    match value {
        Some(value) => env.insert(name.to_string(), value),
        None => env.remove(name),
    };
}

#[cfg(test)]
#[path = "host_jobs_tests.rs"]
mod tests;
