//! Where the redirected tools install executables. The host's `PATH` names
//! none of these directories, and the stage's own commands can write them all,
//! so they never go on the `PATH` of a process outside the sandbox: claude and
//! the hooks would run what a session planted under the name of a missing
//! tool. The variable names them for the commands inside it
//! (`launch::wrapper::command_env`).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

/// The variable holding the directories, separated by `:`.
pub const TOOL_PATH_ENV: &str = "LOOM_TOOL_PATH";

/// A variable the cache sets, and where its tool then installs executables:
/// `gem install`, `cpanm`, `dart pub global activate`, `mix escript.install`,
/// `dotnet tool install --global` and `cabal install`.
const INSTALL_DIRS: [(&str, &str); 6] = [
    ("GEM_HOME", "gems/bin"),
    ("PERL5LIB", "perl5/bin"),
    ("PUB_CACHE", "pub/bin"),
    ("MIX_HOME", "mix/escripts"),
    ("DOTNET_CLI_HOME", "dotnet/.dotnet/tools"),
    ("CABAL_DIR", "cabal/bin"),
];

/// Name the install directories of the tools `env` redirects below `root`. A
/// root holding the separator names none.
pub(super) fn set(env: &mut BTreeMap<String, OsString>, root: &Path) {
    let dirs = INSTALL_DIRS
        .iter()
        .filter(|(variable, _)| env.contains_key(*variable))
        .map(|(_, dir)| root.join(dir));
    if let Ok(path) = std::env::join_paths(dirs) {
        env.insert(TOOL_PATH_ENV.to_string(), path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool_path(variables: &[(&str, &str)], root: &str) -> Option<OsString> {
        let mut env = variables
            .iter()
            .map(|(name, value)| (name.to_string(), value.into()))
            .collect();
        set(&mut env, Path::new(root));
        env.remove(TOOL_PATH_ENV)
    }

    #[test]
    fn only_the_redirected_tools_are_named() {
        let redirected = [
            ("GEM_HOME", "/root/gems"),
            ("MIX_HOME", "/root/mix"),
            ("DOTNET_CLI_HOME", "/root/dotnet"),
        ];
        assert_eq!(
            tool_path(&redirected, "/root").unwrap(),
            "/root/gems/bin:/root/mix/escripts:/root/dotnet/.dotnet/tools"
        );
    }

    #[test]
    fn a_root_that_cannot_go_on_a_path_names_nothing() {
        assert_eq!(tool_path(&[("GEM_HOME", "/a:b/gems")], "/a:b"), None);
    }
}
