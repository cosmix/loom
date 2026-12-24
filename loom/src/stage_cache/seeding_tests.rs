use super::*;
use crate::stage_cache::tests::{temp, var};
use crate::stage_cache::{host_env_from, seed_read_roots, Consumer, StageCache};
use std::os::unix::fs::symlink;

impl Seeding {
    /// `env` with no seed refused.
    pub(in crate::stage_cache) fn unrefused(env: &BTreeMap<String, OsString>) -> Seeding {
        Seeding {
            env: env.clone(),
            refused: Vec::new(),
        }
    }
}

struct Host {
    _dirs: Vec<tempfile::TempDir>,
    home: PathBuf,
    tree: PathBuf,
    cache: StageCache,
}

impl Host {
    fn new() -> Host {
        let ((repo_dir, repo), (home_dir, home), (tree_dir, tree)) = (temp(), temp(), temp());
        let cache = StageCache::resolve(&repo, "alpha", &home, None)
            .unwrap()
            .with_socket_dir(Path::new("/private"));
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

    fn env_with(&self, extra: &[(&str, &Path)]) -> BTreeMap<String, OsString> {
        let vars = [("HOME", self.home.as_path())];
        let vars = vars.iter().chain(extra);
        host_env_from(vars.map(|(name, path)| ((*name).into(), path.as_os_str().to_owned())))
    }
}

/// One refused seed takes only its own directory: the operator's gems and
/// depot stay named and readable, and so does everything else HOME decides.
#[test]
fn a_refused_seed_leaves_the_other_tools_their_host_directories() {
    let host = Host::new();
    let secret = host.mkdir(".ssh");
    let planted = host.tree.join("planted");
    std::fs::create_dir_all(&planted).unwrap();
    host.mkdir(".mix");
    let gems = host.mkdir("gemset/gems");
    let packages = host.mkdir(".julia/packages");
    host.mkdir(".cache/puppeteer");
    for (target, link) in [
        (&secret, ".cache/selenium/chrome"),
        (&planted, ".cache/selenium/firefox"),
    ] {
        host.mkdir(".cache/selenium");
        symlink(target, host.home.join(link)).unwrap();
    }
    let vars = host.env_with(&[("GEM_HOME", &host.home.join("gemset"))]);

    let env = host
        .cache
        .environment(Consumer::HostJob, &host.tree, &vars, None);
    let roots = seed_read_roots(&vars, &[host.tree.as_path()]);

    let gemset = host.home.join("gemset").display().to_string();
    assert_eq!(var(&env, "GEM_PATH"), Some(format!("{gemset}:")));
    let depots = var(&env, "JULIA_DEPOT_PATH").unwrap();
    assert!(depots.contains(host.home.join(".julia").to_str().unwrap()));
    assert_eq!(var(&env, "MIX_HOME"), None, "the operator's Mix is hidden");
    for kept in [gems, packages, host.home.join(".cache/puppeteer")] {
        assert!(roots.contains(&kept), "{roots:?}");
    }
    assert!(
        !roots.contains(&secret) && !roots.contains(&planted),
        "{roots:?}"
    );
}

/// A depot, gem directory or NuGet folder holding a refused seed is not named
/// either, while the other named directories are.
#[test]
fn a_directory_holding_a_refused_seed_is_neither_named_nor_granted() {
    let host = Host::new();
    let secret = host.mkdir(".aws");
    let planted = host.tree.join("planted");
    std::fs::create_dir_all(&planted).unwrap();
    for dir in ["depot", "gemset", ".nuget"] {
        host.mkdir(dir);
    }
    symlink(&secret, host.home.join("depot/packages")).unwrap();
    symlink(&planted, host.home.join("gemset/gems")).unwrap();
    symlink(&secret, host.home.join(".nuget/packages")).unwrap();
    let kept = host.mkdir("other/packages");
    let depots = std::env::join_paths([host.home.join("depot"), host.home.join("other")]).unwrap();
    let gemset = host.home.join("gemset");
    let vars = host.env_with(&[("JULIA_DEPOT_PATH", depots.as_ref()), ("GEM_HOME", &gemset)]);

    let env = host
        .cache
        .environment(Consumer::Session, &host.tree, &vars, None);

    let own = host.cache.root().join("julia");
    let expected = format!("{}:{}:", own.display(), host.home.join("other").display());
    assert_eq!(var(&env, "JULIA_DEPOT_PATH"), Some(expected));
    assert_eq!(var(&env, "GEM_PATH"), None);
    assert_eq!(var(&env, "NUGET_FALLBACK_PACKAGES"), None);
    assert_eq!(seed_read_roots(&vars, &[host.tree.as_path()]), [kept]);
}
