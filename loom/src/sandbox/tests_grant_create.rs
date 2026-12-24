use super::*;
use crate::plan::schema::{SandboxConfig, StageSandboxConfig, StageType};
use std::os::unix::fs::symlink;
use tempfile::TempDir;

struct Host {
    _temp: TempDir,
    home: PathBuf,
    cwd: PathBuf,
}

impl Host {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let (home, cwd) = (root.join("home"), root.join("repo/.worktrees/s1"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&cwd).unwrap();
        Self {
            _temp: temp,
            home,
            cwd,
        }
    }

    fn repo(&self) -> PathBuf {
        self.cwd.ancestors().nth(2).unwrap().to_path_buf()
    }

    fn absent(&self, entries: &[&str]) -> Vec<PathBuf> {
        let mut config = crate::sandbox::merge_config(
            &SandboxConfig::default(),
            &StageSandboxConfig::default(),
            StageType::Standard,
            &Default::default(),
        );
        config.filesystem.allow_write = entries.iter().map(|e| e.to_string()).collect();
        self.at_site(|site| absent_grant_dirs(&config, site))
    }

    fn at_site<T>(&self, run: impl FnOnce(&GrantSite<'_>) -> T) -> T {
        run(&GrantSite {
            cwd: &self.cwd,
            work_dir: &self.repo().join(".loom/work"),
            home: Some(&self.home),
        })
    }

    fn create_dirs(&self, dirs: &[PathBuf]) {
        self.at_site(|site| create_grant_dirs(dirs, site, "s1"));
    }

    fn create(&self, entries: &[&str]) {
        self.create_dirs(&self.absent(entries));
    }
}

#[test]
fn every_directory_spelling_is_created() {
    let host = Host::new();
    let absolute = host.home.join("abs/store");
    let double = format!("/{}", host.home.join("double").display());
    host.create(&[
        "~/.m2",
        "~/.local/lib/python3.12",
        "~/slash.d/",
        "~/glob.store/**",
        " ~/.config/tool ",
        absolute.to_str().unwrap(),
        &double,
    ]);
    for dir in [
        ".m2",
        ".local/lib/python3.12",
        "slash.d",
        "glob.store",
        ".config/tool",
        "abs/store",
        "double",
    ] {
        assert!(host.home.join(dir).is_dir(), "{dir}");
    }
}

#[test]
fn a_name_that_reads_as_a_file_is_left_to_the_operator() {
    let host = Host::new();
    let files = [
        "~/.npmrc",
        "~/.gitconfig",
        "~/.git-credentials",
        "~/.profile",
        "~/.env",
        "~/.env.local",
        "~/.tool.json",
        "~/state/db.sqlite3",
        "~/.ssh/config",
        "~/cargo/.package-cache",
        "~/.psql_history",
        "~/.mysql_history",
        "~/data/python-history",
        "~/.vault-token",
        "~/data/access_token",
        "~/.viminfo",
        "~/data/.viminfo",
        "~/.ssh/id_ed25519",
    ];
    assert_eq!(host.absent(&files), Vec::<PathBuf>::new());
    for file in files {
        assert!(!spawn_creates_grant(file, Some(&host.home)), "{file}");
    }
}

/// Nothing in `~/.lesshst` says it is a file, and creating it breaks the tool.
#[test]
fn an_unfamiliar_hidden_name_in_the_home_needs_a_trailing_slash() {
    let host = Host::new();
    let absolute = host.home.join(".lesshst").display().to_string();
    for entry in ["~/.lesshst", absolute.as_str()] {
        assert!(host.absent(&[entry]).is_empty(), "{entry}");
        assert!(!spawn_creates_grant(entry, Some(&host.home)), "{entry}");
    }
    let created = [
        "~/.unfamiliar/",
        "~/.other/**",
        "~/.terminfo",
        "~/tool/.state",
    ];
    host.create(&created);
    for dir in [".unfamiliar", ".other", ".terminfo", "tool/.state"] {
        assert!(host.home.join(dir).is_dir(), "{dir}");
    }
}

/// A link put on the way after the grants were judged must not be followed.
#[test]
fn a_grant_that_comes_to_lead_into_a_control_surface_is_not_created() {
    let host = Host::new();
    let claude = host.home.join(".claude");
    std::fs::create_dir(&claude).unwrap();
    let judged = host.absent(&["~/tool/agents", "~/after"]);
    assert_eq!(judged.len(), 2);
    symlink(&claude, host.home.join("tool")).unwrap();

    host.create_dirs(&judged);

    assert!(!claude.join("agents").exists());
    assert!(host.home.join("after").is_dir());
}

#[test]
fn entries_loom_does_not_resolve_or_refuses_are_left_alone() {
    let host = Host::new();
    let in_cwd = host.cwd.join("out").display().to_string();
    let entries = [
        "",
        "build/out",
        "build/**",
        "~/a/*",
        "~/a*/**",
        "~/a/../b",
        "~/${LOOM_TEST_UNSET}/x",
        "~someone/x",
        in_cwd.as_str(),
    ];
    assert_eq!(host.absent(&entries), Vec::<PathBuf>::new());
}

#[test]
fn a_control_surface_is_not_created_directly_or_through_a_link() {
    let host = Host::new();
    let claude = host.home.join(".claude");
    std::fs::create_dir(&claude).unwrap();
    symlink(&claude, host.home.join("alias")).unwrap();
    let sibling = host.repo().join(".worktrees/s2").display().to_string();
    let entries = ["~/.claude/agents", "~/alias/agents", sibling.as_str()];
    assert_eq!(host.absent(&entries), Vec::<PathBuf>::new());
}

/// `loom plan verify` accepts exactly the absent entries a spawn creates.
#[test]
fn a_plan_may_name_the_directories_a_spawn_creates() {
    let host = Host::new();
    let absolute = host.home.join("abs/store").display().to_string();
    for entry in ["~/.m2", "~/.config/tool/", absolute.as_str()] {
        assert!(spawn_creates_grant(entry, Some(&host.home)), "{entry}");
        assert_eq!(host.absent(&[entry]).len(), 1, "{entry}");
    }
    for entry in [
        "~/.npmrc",
        "~/.claude/agents",
        "~/a/../b",
        "/srv/${LOOM_TEST_UNSET}/x",
        "/srv/repo/.loom/work/x",
        "build/out",
    ] {
        assert!(!spawn_creates_grant(entry, Some(&host.home)), "{entry}");
        assert!(host.absent(&[entry]).is_empty(), "{entry}");
    }
}

#[test]
fn a_directory_that_cannot_be_created_is_not_promised() {
    let host = Host::new();
    std::fs::write(host.home.join("file"), "x").unwrap();
    symlink(host.home.join("nowhere"), host.home.join("link")).unwrap();
    for entry in ["~/file/below", "~/link", "~/link/below"] {
        assert!(!spawn_creates_grant(entry, Some(&host.home)), "{entry}");
    }
}

#[test]
fn existing_and_repeated_entries_are_listed_at_most_once() {
    let host = Host::new();
    std::fs::create_dir(host.home.join("there")).unwrap();
    let listed = host.absent(&["~/there", "~/there/**", "~/new", "~/new/**"]);
    assert_eq!(listed, vec![host.home.join("new")]);
}

#[test]
fn a_dangling_symlink_is_not_followed() {
    let host = Host::new();
    let target = host.home.join("elsewhere");
    symlink(&target, host.home.join("link")).unwrap();
    host.create(&["~/link", "~/link/below"]);
    assert!(!target.exists());
}

#[test]
fn a_failed_creation_does_not_stop_the_next() {
    let host = Host::new();
    std::fs::write(host.home.join("file"), "x").unwrap();
    host.create(&["~/file/below", "~/after"]);
    assert!(host.home.join("after").is_dir());
}
