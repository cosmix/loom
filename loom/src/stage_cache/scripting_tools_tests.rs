use super::*;
use crate::stage_cache::environment::ROOT_DIRS;
use std::collections::BTreeSet;
use tempfile::TempDir;

type Env = BTreeMap<String, OsString>;

const ROOT: &str = "/stage/root";

fn host(home: &Path, vars: &[(&str, &str)]) -> Env {
    let mut env: Env = [("HOME".to_string(), home.into())].into();
    env.extend(vars.iter().map(|(k, v)| (k.to_string(), v.into())));
    env
}

fn vars(host_env: &Env, macos: bool) -> Env {
    let mut env = Env::new();
    set_for(
        &mut env,
        Path::new(ROOT),
        &Seeding::unrefused(host_env),
        macos,
    );
    env
}

fn at_root(child: &str) -> OsString {
    Path::new(ROOT).join(child).into()
}

fn mkdirs(home: &Path, dirs: &[&str]) {
    for dir in dirs {
        std::fs::create_dir_all(home.join(dir)).unwrap();
    }
}

#[test]
fn every_tool_is_pointed_below_the_root_without_creating_anything() {
    let home = TempDir::new().unwrap();
    let env = vars(&host(home.path(), &[]), true);
    for (name, child) in ROOT_PATHS.iter().chain(MACOS_ROOT_PATHS) {
        assert_eq!(env.get(*name), Some(&at_root(child)), "{name}");
    }
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
}

#[test]
fn names_and_directories_are_distinct_from_each_other_and_from_the_shared_table() {
    let absent = WHEN_ABSENT.iter().chain(MACOS_WHEN_ABSENT);
    let own: Vec<(&str, &str)> = ROOT_PATHS
        .iter()
        .copied()
        .chain(absent.map(|tool| (tool.name, tool.child)))
        .chain([("JULIA_DEPOT_PATH", "julia"), ("PERL5LIB", "perl5")])
        .chain(ROOT_DIRS)
        .collect();
    let names: BTreeSet<_> = own.iter().map(|(name, _)| name).collect();
    let children: BTreeSet<_> = own.iter().map(|(_, child)| child).collect();
    assert_eq!(names.len(), own.len());
    assert_eq!(children.len(), own.len());
}

#[test]
fn variables_that_move_configuration_or_break_the_tool_stay_unset() {
    let home = TempDir::new().unwrap();
    let env = vars(&host(home.path(), &[]), true);
    for name in [
        "COMPOSER_HOME",
        "BUNDLE_USER_HOME",
        "BUNDLE_PATH",
        "HELM_CONFIG_HOME",
        "HF_HOME",
        "KUBECONFIG",
        "HATCH_CONFIG",
        "TF_PLUGIN_CACHE_DIR",
        "NX_CACHE_DIRECTORY",
        "NX_WORKSPACE_DATA_DIRECTORY",
        "TFLINT_PLUGIN_DIR",
    ] {
        assert!(!env.contains_key(name), "{name}");
    }
}

#[test]
fn linux_leaves_the_macos_only_variables_to_the_xdg_cache() {
    let home = TempDir::new().unwrap();
    let env = vars(&host(home.path(), &[]), false);
    let absent = MACOS_WHEN_ABSENT.iter().map(|tool| tool.name);
    for name in MACOS_ROOT_PATHS.iter().map(|(name, _)| *name).chain(absent) {
        assert!(!env.contains_key(name), "{name}");
    }
}

#[test]
fn a_tool_with_host_installs_keeps_them_and_one_without_gets_the_root() {
    let bare = TempDir::new().unwrap();
    let full = TempDir::new().unwrap();
    for tool in WHEN_ABSENT.iter().chain(MACOS_WHEN_ABSENT) {
        mkdirs(full.path(), &[tool.host]);
    }
    let without = vars(&host(bare.path(), &[]), true);
    let with = vars(&host(full.path(), &[]), true);
    for tool in WHEN_ABSENT.iter().chain(MACOS_WHEN_ABSENT) {
        let name = tool.name;
        assert_eq!(without.get(name), Some(&at_root(tool.child)), "{name}");
        assert_eq!(with.get(name), None, "{name}");
    }
}

#[test]
fn an_unknown_home_hides_no_host_install_or_configuration() {
    let env = vars(&Env::new(), true);
    for tool in WHEN_ABSENT.iter().chain(MACOS_WHEN_ABSENT) {
        assert_eq!(env.get(tool.name), None, "{}", tool.name);
    }
    assert_eq!(env["JULIA_DEPOT_PATH"], "/stage/root/julia:");
}

#[test]
fn hex_moves_only_while_the_operator_has_no_hex_configuration() {
    let home = TempDir::new().unwrap();
    mkdirs(home.path(), &[".hex/packages"]);
    let env = host(home.path(), &[]);
    assert_eq!(vars(&env, false).get("HEX_HOME"), Some(&at_root("hex")));
    std::fs::write(home.path().join(".hex/hex.config"), "").unwrap();
    assert_eq!(vars(&env, false).get("HEX_HOME"), None);
}

#[test]
fn julia_writes_the_stage_depot_and_reads_the_hosts_and_the_bundled_one() {
    let env = vars(&host(Path::new("/home/user"), &[]), false);
    assert_eq!(
        env["JULIA_DEPOT_PATH"],
        "/stage/root/julia:/home/user/.julia:"
    );
    let named = host(
        Path::new("/home/user"),
        &[("JULIA_DEPOT_PATH", "/depots/a::relative:/stage/root/x:/b")],
    );
    assert_eq!(
        vars(&named, false)["JULIA_DEPOT_PATH"],
        "/stage/root/julia:/depots/a:/b:"
    );
}

#[test]
fn relocated_host_gems_stay_on_the_gem_path_beside_the_defaults() {
    let home = Path::new("/home/user");
    assert_eq!(vars(&host(home, &[]), false).get("GEM_PATH"), None);
    let relocated = host(
        home,
        &[
            ("GEM_HOME", "/rvm/gems/app"),
            (
                "GEM_PATH",
                "/rvm/gems/app:/stage/root/gems:/rvm/gems/global",
            ),
        ],
    );
    let env = vars(&relocated, false);
    assert_eq!(env["GEM_HOME"], at_root("gems"));
    assert_eq!(env["GEM_PATH"], "/rvm/gems/app:/rvm/gems/global:");
}

#[test]
fn cpanm_installs_where_perl_looks_unless_the_root_holds_whitespace() {
    let host_env = host(Path::new("/home/user"), &[]);
    let env = vars(&host_env, false);
    assert_eq!(env["PERL_CPANM_OPT"], "--local-lib=/stage/root/perl5");
    assert_eq!(env["PERL5LIB"], "/stage/root/perl5/lib/perl5");

    let mut spaced = Env::new();
    let host = Seeding::unrefused(&host_env);
    set_for(&mut spaced, Path::new("/a b/root"), &host, false);
    assert!(!spaced.contains_key("PERL_CPANM_OPT"));
    assert!(!spaced.contains_key("PERL5LIB"));
    assert_eq!(spaced["PERL_CPANM_HOME"], "/a b/root/cpanm");
}

#[test]
fn seeds_are_existing_package_directories_without_their_credentials() {
    let home = TempDir::new().unwrap();
    let dirs = [
        ".gem/ruby/3.3.0",
        ".julia/packages",
        ".julia/servers/pkg.example",
        ".pub-cache/hosted",
        ".pub-cache/bin",
        ".cache/selenium/chrome",
        "gemset/gems",
        "gemset/bin",
        "Library/Caches/ms-playwright",
    ];
    mkdirs(home.path(), &dirs);
    let secrets = [
        ".gem/credentials",
        ".julia/servers/pkg.example/auth.toml",
        ".pub-cache/credentials.json",
        ".cache/selenium/se-config.toml",
        "gemset/credentials",
    ];
    for secret in secrets {
        std::fs::write(home.path().join(secret), "fixture").unwrap();
    }
    let gemset = home.path().join("gemset");
    let env = host(home.path(), &[("GEM_HOME", gemset.to_str().unwrap())]);

    let found = seeds_for(&env, false);

    let expected = [
        ".gem/ruby",
        ".pub-cache/hosted",
        ".cache/selenium/chrome",
        ".julia/packages",
        "gemset/gems",
    ];
    assert_eq!(found, expected.map(|dir| home.path().join(dir)));
    for secret in secrets {
        let secret = home.path().join(secret);
        assert!(!found.iter().any(|seed| secret.starts_with(seed)));
    }
    let macos = seeds_for(&env, true);
    assert!(macos.contains(&home.path().join("Library/Caches/ms-playwright")));
}

#[test]
fn every_host_variable_read_is_published() {
    let home = TempDir::new().unwrap();
    let all = host(
        home.path(),
        &[
            ("JULIA_DEPOT_PATH", "/depot"),
            ("GEM_HOME", "/gem-home"),
            ("GEM_PATH", "/gem-path"),
        ],
    );
    let published: Env = all
        .iter()
        .filter(|(name, _)| HOST_NAMES.contains(&name.as_str()))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    assert_eq!(vars(&published, false), vars(&all, false));
    assert_eq!(vars(&published, false)["GEM_PATH"], "/gem-home:/gem-path:");
}
