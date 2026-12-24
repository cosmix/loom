//! Launch-level proof that the command script and capsule written by the real
//! launch path carry the stage cache, resolved the way `LaunchHost::stage_cache`
//! resolves it for the stage.

use super::tests_launch_capsule::{capsule_of, fixture, launch, Fixture};
use super::*;
use crate::orchestrator::terminal::launch::tests_session_settings::ALL_KINDS;
use crate::sandbox::settings::policy::HostVariables;

/// The root `LaunchHost::stage_cache` resolves for `stage-1`, as a string.
fn stage_root(fixture: &Fixture) -> String {
    fixture
        .host
        .stage_cache(&fixture.work_dir, "stage-1")
        .unwrap()
        .root()
        .display()
        .to_string()
}

/// The value the wrapper's `exec env -i` line assigns to `name`. Export lines
/// are `    'NAME=value' \` (single quotes only when the value needs them).
fn exported(wrapper: &str, name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    wrapper.lines().find_map(|line| {
        let assignment = line.trim().strip_suffix('\\')?.trim();
        let assignment = assignment
            .strip_prefix('\'')
            .and_then(|rest| rest.strip_suffix('\''))
            .unwrap_or(assignment);
        assignment.strip_prefix(&prefix).map(str::to_string)
    })
}

/// The value the script that precedes the session's commands gives `name`.
fn for_commands(wrapper: &str, name: &str) -> Option<String> {
    let script = exported(wrapper, "CLAUDE_ENV_FILE").unwrap();
    let script = std::fs::read_to_string(script).unwrap();
    let prefix = format!("export {name}=");
    let value = script.lines().find_map(|line| line.strip_prefix(&prefix))?;
    Some(value.trim_matches('\'').to_string())
}

fn allow_write(fixture: &Fixture, session: &Session) -> Vec<String> {
    capsule_of(fixture, session)["sandbox"]["filesystem"]["allowWrite"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_stage_sessions_commands_get_the_go_and_xdg_caches_under_the_stage_cache_root() {
    let fixture = fixture();
    let root = stage_root(&fixture);
    let (_, wrapper) = launch(&fixture, SessionType::Stage);
    assert_eq!(
        for_commands(&wrapper, "GOCACHE"),
        Some(format!("{root}/go-build")),
        "{wrapper}"
    );
    assert_eq!(
        for_commands(&wrapper, "XDG_CACHE_HOME"),
        Some(format!("{root}/xdg")),
        "{wrapper}"
    );
}

#[test]
fn a_stage_session_capsule_allows_writing_the_stage_cache_root_and_the_root_exists() {
    let fixture = fixture();
    let root = stage_root(&fixture);
    let (session, _) = launch(&fixture, SessionType::Stage);
    assert!(allow_write(&fixture, &session).contains(&root));
    assert!(
        Path::new(&root).is_dir(),
        "Claude Code skips an allowWrite path that does not exist"
    );
}

#[test]
fn a_launch_creates_the_cargo_caches_its_capsule_grants() {
    let mut fixture = fixture();
    let home = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(home.path().join(".cargo")).unwrap();
    std::fs::create_dir(home.path().join(".rustup")).unwrap();
    fixture.host.home = Some(home.path().to_path_buf());

    let (session, wrapper) = launch(&fixture, SessionType::Stage);

    let granted = allow_write(&fixture, &session);
    for dir in [
        ".cargo/registry",
        ".cargo/git",
        ".rustup/update-hashes",
        ".rustup/tmp",
    ] {
        assert!(granted.contains(&format!("~/{dir}")), "{granted:?}");
        assert!(home.path().join(dir).is_dir(), "{dir} was not created");
    }
    assert_eq!(exported(&wrapper, "CARGO_HOME"), None);
}

#[test]
fn a_launch_grants_creates_and_exports_the_caches_of_relocated_homes() {
    let mut fixture = fixture();
    let host = tempfile::TempDir::new().unwrap();
    let base = host.path().canonicalize().unwrap();
    let (cargo, rustup) = (base.join("cargo"), base.join("rustup"));
    for dir in [&cargo, &rustup, &base.join("home")] {
        std::fs::create_dir(dir).unwrap();
    }
    fixture.host.home = Some(base.join("home"));
    let _variables = HostVariables::set(&[("CARGO_HOME", &cargo), ("RUSTUP_HOME", &rustup)]);

    let (session, wrapper) = launch(&fixture, SessionType::Stage);

    let granted = allow_write(&fixture, &session);
    for dir in [
        cargo.join("registry"),
        cargo.join("git"),
        rustup.join("update-hashes"),
        rustup.join("tmp"),
    ] {
        assert!(granted.contains(&dir.display().to_string()), "{granted:?}");
        assert!(dir.is_dir(), "{} was not created", dir.display());
    }
    for (name, home) in [("CARGO_HOME", &cargo), ("RUSTUP_HOME", &rustup)] {
        let home = home.display().to_string();
        assert!(!granted.contains(&home), "{granted:?}");
        assert_eq!(exported(&wrapper, name), Some(home), "{wrapper}");
    }
    let denied = &capsule_of(&fixture, &session)["sandbox"]["filesystem"]["denyRead"];
    let credentials = format!("/{}/credentials.toml", cargo.display());
    assert!(denied.as_array().unwrap().contains(&credentials.into()));
}

/// claude's hooks, status line and MCP servers run outside the sandbox with
/// claude's environment. A directory the session writes, named there as a place
/// to load code or configuration from, would let it leave the sandbox.
#[test]
fn claude_is_given_no_variable_of_the_stage_cache() {
    let fixture = fixture();
    let cache = fixture
        .host
        .stage_cache(&fixture.work_dir, "stage-1")
        .unwrap();
    let host_env = crate::stage_cache::host_env_from_process();
    let session = crate::stage_cache::Consumer::Session;
    let names = cache.environment(session, Path::new("/tree"), &host_env, None);
    assert!(names.contains_key("PERL5LIB"), "{names:?}");
    for kind in ALL_KINDS {
        let (_, wrapper) = launch(&fixture, kind);
        for name in names.keys() {
            assert_eq!(exported(&wrapper, name), None, "{kind}: {name}");
        }
        let root = stage_root(&fixture);
        assert!(!wrapper.contains(&root), "{kind}: {wrapper}");
    }
}

/// claude and the hooks run outside the sandbox, so the stage's install
/// directories reach only the commands the script named here precedes.
#[test]
fn a_session_finds_the_stages_installed_tools_through_its_command_script_alone() {
    let fixture = fixture();
    let root = stage_root(&fixture);
    let (_, wrapper) = launch(&fixture, SessionType::Stage);
    let named = for_commands(&wrapper, "LOOM_TOOL_PATH").unwrap();
    assert!(named.starts_with(&format!("{root}/gems/bin:")), "{named}");
    for path in ["PATH", "LOOM_HOOK_PATH"] {
        let path = exported(&wrapper, path).unwrap_or_default();
        assert!(!path.contains(&root), "{path}");
    }
}

/// Variables only: under `cfg(test)` the cache root sits in the repository's
/// `.loom/work`, which is inside the cwd of every non-Stage kind, so the
/// capsule builder drops the redundant grant for them
/// (`sandbox::grant_paths::is_inside_cwd`). A real root is outside the repo.
#[test]
fn the_commands_of_every_session_kind_get_that_stages_cache_root() {
    let fixture = fixture();
    let root = stage_root(&fixture);
    for kind in ALL_KINDS {
        let (_, wrapper) = launch(&fixture, kind);
        assert_eq!(
            for_commands(&wrapper, "GOCACHE"),
            Some(format!("{root}/go-build")),
            "{kind}: {wrapper}"
        );
        assert_eq!(
            for_commands(&wrapper, "XDG_CACHE_HOME"),
            Some(format!("{root}/xdg")),
            "{kind}"
        );
    }
}

#[test]
fn sessions_of_different_stages_get_different_cache_roots() {
    let fixture = fixture();
    let other = fixture
        .host
        .stage_cache(&fixture.work_dir, "stage-2")
        .unwrap();
    assert_ne!(other.root().display().to_string(), stage_root(&fixture));
}

#[test]
fn a_stage_session_wrapper_exports_the_project_docs_root() {
    let fixture = fixture();
    std::fs::create_dir_all(fixture.repo.join("docs/loom/knowledge")).unwrap();
    std::fs::write(fixture.repo.join("docs/loom/knowledge/INDEX.md"), "").unwrap();
    let (_, wrapper) = launch(&fixture, SessionType::Stage);
    assert_eq!(
        exported(&wrapper, "LOOM_DOCS_ROOT").as_deref(),
        Some("docs"),
        "{wrapper}"
    );
}

/// Each launch creates the knowledge directory it denies, empty: in the worktree
/// and, for the kinds that run there, in the checkout.
#[test]
fn a_retried_stage_follows_a_docs_root_chosen_after_its_first_session() {
    let fixture = fixture();
    let worktree = fixture.repo.join(".worktrees/stage-1");
    for kind in [SessionType::Stage, SessionType::Adjudication] {
        launch(&fixture, kind);
    }
    for tree in [&worktree, &fixture.repo] {
        assert!(tree.join("doc/loom/knowledge").is_dir());
    }

    let config = fixture.work_dir.join("config.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    std::fs::write(&config, format!("{text}\n[docs]\nroot = \"docs\"\n")).unwrap();
    for _ in 0..2 {
        let (_, wrapper) = launch(&fixture, SessionType::Stage);
        let exported = exported(&wrapper, "LOOM_DOCS_ROOT");
        assert_eq!(exported.as_deref(), Some("docs"), "{wrapper}");
        assert!(worktree.join("docs/loom/knowledge").is_dir());
    }
}
