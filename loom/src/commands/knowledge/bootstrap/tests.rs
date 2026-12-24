use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use clap::Parser;
use tempfile::TempDir;

use super::clusters::Cluster;
use super::confine::Confinement;
use super::graph::require_snapshot;
use super::prompt::{self, PlanSummary};
use super::receipt::{ClusterStatus, RefreshPlan};
use super::{
    acquire_run_lock, ensure_loom_ignored, resolve_model_effort, run_confined, scaffold,
    tier1_gaps, work_set, Session, WorkItem, BOOTSTRAP_DIR,
};
use crate::cli::BootstrapArgs;
use crate::context::refresh::{SnapshotAction, SnapshotOutcome, SourceGraphCounters};
use crate::context::store::ContextStore;
use crate::fs::docs_root::DocsRoot;
use crate::fs::knowledge::templates::default_content;
use crate::fs::knowledge::{KnowledgeDir, KnowledgeFile, KnowledgeTarget};
use crate::orchestrator::terminal::launch::{session_settings_path, OperatorCapsule};
use crate::user_config::parse_document;

fn cluster(id: &str, files: usize) -> Cluster {
    Cluster {
        id: id.to_string(),
        files: (0..files).map(|i| format!("{id}/f{i}.rs")).collect(),
        symbols: files,
        digest: format!("sha256:{id}"),
        hot_files: Vec::new(),
    }
}

fn refresh_plan(statuses: &[(&str, ClusterStatus)], removed: &[&str]) -> RefreshPlan {
    RefreshPlan {
        statuses: statuses
            .iter()
            .map(|(id, status)| (id.to_string(), *status))
            .collect(),
        removed: removed.iter().map(|id| id.to_string()).collect(),
    }
}

fn summary<'a>(
    clusters: &'a [Cluster],
    plan: &'a RefreshPlan,
    work: &'a [WorkItem<'a>],
    gaps: &'a [KnowledgeFile],
    refresh: bool,
) -> PlanSummary<'a> {
    PlanSummary {
        repo_root: Path::new("/repo"),
        source_revision: "abc123",
        coverage: "coverage: test",
        refresh,
        clusters,
        plan,
        work,
        gaps,
    }
}

fn ids(items: &[WorkItem<'_>]) -> Vec<String> {
    items.iter().map(|item| item.cluster.id.clone()).collect()
}

#[test]
fn claude_args_keep_disallowed_tools_before_the_prompt() {
    let brief = Path::new("/repo/.loom/work/bootstrap/brief-1.md");
    let marker = Path::new("/repo/.loom/work/bootstrap/claude-1.done");
    let args = prompt::claude_args(brief, marker, "sonnet", "low", &DocsRoot::default());

    let tools = args.iter().position(|a| a == "--disallowedTools").unwrap();
    assert_eq!(args[tools + 1], "Edit,Write,NotebookEdit");
    let append = args
        .iter()
        .position(|a| a == "--append-system-prompt")
        .unwrap();
    assert!(append > tools + 1);
    assert_eq!(args.last(), Some(&prompt::initial_prompt(brief)));
    assert!(args.last().unwrap().contains("brief-1.md"));
    // Interactive session: no flag forces print/non-interactive mode.
    assert!(!args.iter().any(|a| a == "-p" || a == "--print"));
}

#[test]
fn system_prompt_names_the_marker_touch() {
    let marker = Path::new("/repo/.loom/work/bootstrap/claude-7.done");
    let text = prompt::system_prompt(marker, &DocsRoot::default());
    assert!(text.contains("touch -- /repo/.loom/work/bootstrap/claude-7.done"));
    assert!(text.contains("Write knowledge ONLY with `loom knowledge update`"));
}

#[test]
fn system_prompt_uses_the_shared_quoted_marker_command() {
    let marker = Path::new("/repo with 'quotes' and $(shell)/.loom/work/bootstrap/done");
    let command = crate::pressure::instruction::marker_command(marker);
    assert!(prompt::system_prompt(marker, &DocsRoot::default())
        .contains(&format!("after it: {command}. Do not run it earlier")));
}

#[test]
fn render_brief_lists_work_removed_and_gaps_with_refresh_statuses() {
    use ClusterStatus::{Changed, New, Unchanged};
    let clusters = [cluster("a", 1), cluster("b", 3), cluster("c", 2)];
    let plan = refresh_plan(&[("a", Unchanged), ("b", Changed), ("c", New)], &["gone"]);
    let gaps = [KnowledgeFile::Stack];

    let work = work_set(&clusters, &plan, true);
    let brief = prompt::render_brief(
        &summary(&clusters, &plan, &work, &gaps, true),
        &DocsRoot::default(),
    );
    assert!(brief.contains("| `b` | 3 | 3 | changed | - |"), "{brief}");
    assert!(brief.contains("| `c` | 2 | 2 | new | - |"), "{brief}");
    assert!(!brief.contains("| `a` |"), "{brief}");
    assert!(brief.contains("- removed: gone"), "{brief}");
    assert!(brief.contains("- `doc/loom/knowledge/stack.md`"), "{brief}");

    let work = work_set(&clusters, &plan, false);
    let brief = prompt::render_brief(
        &summary(&clusters, &plan, &work, &gaps, false),
        &DocsRoot::default(),
    );
    assert!(brief.contains("| `a` | 1 | 1 | - |"), "{brief}");
    assert!(brief.contains("| `b` | 3 | 3 | - |"), "{brief}");
    assert!(brief.contains("| `c` | 2 | 2 | - |"), "{brief}");
    for status in ["new", "changed", "unchanged"] {
        assert!(!brief.contains(&format!("| {status} |")), "{brief}");
    }
}

#[test]
fn brief_and_system_prompt_name_the_resolved_docs_root() {
    let root = DocsRoot::parse("docs").unwrap();
    let clusters = [cluster("a", 1)];
    let plan = refresh_plan(&[("a", ClusterStatus::New)], &[]);
    let gaps = [KnowledgeFile::Stack];
    let work = work_set(&clusters, &plan, false);
    let brief = prompt::render_brief(&summary(&clusters, &plan, &work, &gaps, false), &root);
    assert!(
        brief.contains("- `docs/loom/knowledge/stack.md`"),
        "{brief}"
    );
    assert!(brief.contains("`docs/loom/knowledge/INDEX.md`"), "{brief}");
    let system = prompt::system_prompt(Path::new("/repo/.loom/work/bootstrap/done"), &root);
    assert!(system.contains("(`docs/loom/knowledge/`)"), "{system}");
    for text in [&brief, &system] {
        assert!(!text.contains("doc/loom/knowledge"), "{text}");
    }
}

fn git_repo(gitignore: Option<&str>) -> TempDir {
    let dir = TempDir::new().unwrap();
    // Repo-local excludes beat a developer's global excludes file.
    for args in [
        &["init", "-q"][..],
        &["config", "core.excludesFile", "/dev/null"][..],
    ] {
        let output = Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
    }
    if let Some(content) = gitignore {
        std::fs::write(dir.path().join(".gitignore"), content).unwrap();
    }
    dir
}

#[test]
fn ensure_loom_ignored_writes_in_a_fresh_repo() {
    let repo = git_repo(None);
    ensure_loom_ignored(repo.path()).unwrap();
    let written = std::fs::read_to_string(repo.path().join(".loom/.gitignore")).unwrap();
    assert_eq!(written, "*\n");
}

#[test]
fn ensure_loom_ignored_skips_when_the_repo_ignores_loom() {
    let repo = git_repo(Some(".loom/\n"));
    ensure_loom_ignored(repo.path()).unwrap();
    assert!(!repo.path().join(".loom/.gitignore").exists());
}

#[test]
fn ensure_loom_ignored_writes_when_only_work_is_ignored() {
    let repo = git_repo(Some(".loom/work/\n"));
    ensure_loom_ignored(repo.path()).unwrap();
    assert!(repo.path().join(".loom/.gitignore").exists());
}

#[test]
fn ensure_loom_ignored_refuses_a_symlinked_loom_dir() {
    let repo = git_repo(None);
    let target = TempDir::new().unwrap();
    std::os::unix::fs::symlink(target.path(), repo.path().join(".loom")).unwrap();

    let error = ensure_loom_ignored(repo.path()).unwrap_err().to_string();
    assert!(error.contains("is a symlink"), "{error}");
    assert!(!target.path().join(".gitignore").exists());
}

#[test]
fn tier1_gaps_count_template_only_files() {
    let temp = TempDir::new().unwrap();
    let knowledge = KnowledgeDir::new(temp.path()).unwrap();
    knowledge.initialize().unwrap();
    assert_eq!(tier1_gaps(&knowledge).unwrap().len(), 7);

    // The code path `loom knowledge update stack "..."` takes.
    let target = KnowledgeTarget::parse("stack").unwrap();
    knowledge
        .append_target(&target, "## Build\n\nCargo workspace.")
        .unwrap();
    let gaps = tier1_gaps(&knowledge).unwrap();
    assert_eq!(gaps.len(), 6);
    assert!(!gaps.contains(&KnowledgeFile::Stack));
}

#[test]
fn scaffold_keeps_a_human_file_and_fills_the_rest() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("doc/loom/knowledge");
    std::fs::create_dir_all(&root).unwrap();
    let human = "# Architecture\n\nWritten by hand.\n";
    std::fs::write(root.join("architecture.md"), human).unwrap();

    let knowledge = scaffold(temp.path()).unwrap();

    let architecture = std::fs::read_to_string(root.join("architecture.md")).unwrap();
    assert_eq!(architecture, human);
    for &file in KnowledgeFile::all() {
        if file != KnowledgeFile::Architecture {
            assert_eq!(knowledge.read(file).unwrap(), default_content(file));
        }
    }
    assert_eq!(tier1_gaps(&knowledge).unwrap().len(), 6);
}

fn snapshot(action: SnapshotAction) -> SnapshotOutcome {
    SnapshotOutcome {
        action,
        reason: "context cache is read-only".to_string(),
        revision: String::new(),
        generation: String::new(),
        overlay: None,
        counters: SourceGraphCounters::default(),
        elapsed: Duration::ZERO,
        persisted: true,
        serving: None,
    }
}

#[test]
fn require_snapshot_refuses_an_unavailable_graph() {
    let error = require_snapshot(&snapshot(SnapshotAction::Unavailable))
        .unwrap_err()
        .to_string();
    assert!(error.contains("context cache is read-only"), "{error}");
    assert!(error.contains("no receipt was written"), "{error}");
    require_snapshot(&snapshot(SnapshotAction::Reused)).unwrap();
}

#[test]
fn run_lock_is_exclusive_until_dropped() {
    let temp = TempDir::new().unwrap();
    let first = acquire_run_lock(temp.path()).unwrap();
    let error = acquire_run_lock(temp.path()).unwrap_err().to_string();
    assert!(error.contains("already running"), "{error}");
    drop(first);
    // flock belongs to the open file description: a child another test thread
    // forks while `first` is open keeps a duplicate until its exec closes it,
    // so the release is observed after that window, not at drop.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while let Err(error) = acquire_run_lock(temp.path()) {
        assert!(std::time::Instant::now() < deadline, "{error}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn work_set_drops_unchanged_clusters_only_on_refresh() {
    use ClusterStatus::{Changed, New, Unchanged};
    let clusters = [cluster("a", 1), cluster("b", 1), cluster("c", 1)];
    let plan = refresh_plan(&[("a", New), ("b", Unchanged), ("c", Changed)], &[]);
    assert_eq!(ids(&work_set(&clusters, &plan, true)), ["a", "c"]);
    assert_eq!(ids(&work_set(&clusters, &plan, false)), ["a", "b", "c"]);
}

#[test]
fn structural_only_conflicts_with_model() {
    let parses = |extra: &[&str]| {
        let base = ["loom", "knowledge", "bootstrap", "--structural-only"];
        let args = base.iter().chain(extra).copied();
        crate::cli::Cli::try_parse_from(args).is_ok()
    };
    assert!(!parses(&["--model", "opus"]));
    assert!(parses(&["--refresh"]));
}

fn bootstrap_args(model: Option<&str>, effort: Option<&str>) -> BootstrapArgs {
    BootstrapArgs {
        structural_only: false,
        refresh: false,
        dry_run: false,
        model: model.map(str::to_string),
        effort: effort.map(str::to_string),
    }
}

#[test]
fn resolve_model_effort_falls_back_to_the_config_stage_defaults() {
    let args = bootstrap_args(None, None);
    let user =
        parse_document("[models]\nknowledge_model = \"fable\"\nknowledge_effort = \"low\"\n")
            .unwrap();

    assert_eq!(
        resolve_model_effort(&args, &user),
        ("fable".to_string(), "low".to_string())
    );
}

#[test]
fn resolve_model_effort_prefers_explicit_flags_over_the_config() {
    let args = bootstrap_args(Some("sonnet"), Some("high"));
    let user =
        parse_document("[models]\nknowledge_model = \"fable\"\nknowledge_effort = \"low\"\n")
            .unwrap();

    assert_eq!(
        resolve_model_effort(&args, &user),
        ("sonnet".to_string(), "high".to_string())
    );
}

/// A capsule whose files exist, over `/bin/sh` flags that end at once.
fn fake_capsule(repo: &Path, env: &[(&str, &str)]) -> OperatorCapsule {
    let session_id = "knowledge-test".to_string();
    let settings = session_settings_path(&repo.join(".loom/work"), &session_id);
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(&settings, "{}").unwrap();
    let scratch_dir = repo.join("scratch");
    std::fs::create_dir(&scratch_dir).unwrap();
    OperatorCapsule {
        session_id,
        settings_path: settings.display().to_string(),
        scratch_dir,
        args: ["-c", "exit 0", "--settings"].map(str::to_string).to_vec(),
        env: env
            .iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect(),
    }
}

#[test]
fn the_marker_is_in_the_scratch_directory_and_the_prompt_names_it() {
    let temp = TempDir::new().unwrap();
    let confined = Confinement::new(temp.path(), fake_capsule(temp.path(), &[]));
    let marker = confined.marker();
    assert_eq!(marker, temp.path().join("scratch/bootstrap.done"));

    let text = prompt::system_prompt(&marker, &DocsRoot::default());
    let command = crate::pressure::instruction::marker_command(&marker);
    assert!(text.contains(&command), "{text}");
    assert!(!text.contains("inside the repo's gitignored"), "{text}");
    assert!(text.contains("blocks writes to `.loom/`"), "{text}");
}

#[test]
fn the_dry_run_command_holds_no_secret_value_and_keeps_the_files() {
    let temp = TempDir::new().unwrap();
    let env = [
        ("HOME", "/home/user"),
        ("GITHUB_TOKEN", "canary-token"),
        ("LOOM_CLAUDE_API_KEY", "canary-key"),
        ("HTTPS_PROXY", "http://user:canary-pw@proxy.example"),
        ("AWS_REGION", "eu-west-1"),
        ("LOOM_OPERATOR_CAPSULE", "/repo/capsules/k.settings.json"),
    ];
    let capsule = fake_capsule(temp.path(), &env);
    let settings = capsule.settings_path.clone();
    let confined = Confinement::new(temp.path(), capsule);
    let text = confined.dry_run(Path::new("/bin/claude"), &["--model".to_string()]);

    assert!(!text.contains("canary"), "{text}");
    let root = shell_escape::escape(temp.path().display().to_string().into());
    assert!(
        text.starts_with(&format!(
            "capsule: {settings}\ncd {root} && env -i HOME=/home/user "
        )),
        "{text}"
    );
    assert!(text.contains("GITHUB_TOKEN=\"$GITHUB_TOKEN\""), "{text}");
    assert!(
        text.contains("LOOM_CLAUDE_API_KEY=\"${LOOM_CLAUDE_API_KEY:-$ANTHROPIC_API_KEY}\""),
        "{text}"
    );
    assert!(text.contains("AWS_REGION=eu-west-1"), "{text}");
    let capsule_path = "LOOM_OPERATOR_CAPSULE=/repo/capsules/k.settings.json";
    assert!(text.contains(capsule_path), "{text}");
    assert!(
        text.ends_with("/bin/claude -c 'exit 0' --settings --model"),
        "{text}"
    );
    assert!(Path::new(&settings).exists());
    assert!(temp.path().join("scratch").exists());
}

#[test]
fn the_dry_run_warns_which_shell_values_the_command_line_exposes() {
    let temp = TempDir::new().unwrap();
    let env = [
        ("HOME", "/home/user"),
        ("GITHUB_TOKEN", "canary-token"),
        ("LOOM_CLAUDE_API_KEY", "canary-key"),
    ];
    let confined = Confinement::new(temp.path(), fake_capsule(temp.path(), &env));
    let warning = confined.exposure_warning().unwrap();
    assert!(
        warning.contains("GITHUB_TOKEN, LOOM_CLAUDE_API_KEY in the arguments of env"),
        "{warning}"
    );
    assert!(!warning.contains("canary"), "{warning}");
    assert!(!warning.contains('\n'), "{warning}");

    let other = TempDir::new().unwrap();
    let capsule = fake_capsule(other.path(), &env[..1]);
    let confined = Confinement::new(other.path(), capsule);
    assert_eq!(confined.exposure_warning(), None);
}

fn session<'a>(
    repo_root: &'a Path,
    docs_root: &'a DocsRoot,
    knowledge_root: &'a Path,
    store: &'a ContextStore,
) -> Session<'a> {
    Session {
        repo_root,
        docs_root,
        knowledge_root,
        store,
        source_revision: "abc123",
        coverage: "coverage: test",
    }
}

#[test]
fn a_refused_capsule_leaves_no_brief_and_starts_nothing() {
    let repo = git_repo(None);
    let root = repo.path();
    scaffold(root).unwrap();
    let (knowledge_root, store) = crate::context::retrieve::resolve_roots(root).unwrap();
    let docs_root = DocsRoot::default();
    let session = session(root, &docs_root, &knowledge_root, &store);
    // A stand-in `claude` that would leave a file behind if it were started.
    let claude = root.join("claude");
    std::fs::write(&claude, "#!/bin/sh\ntouch started\n").unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();

    let args = bootstrap_args(None, None);
    let refused = Err(anyhow::anyhow!("no capsule"));
    let error = run_confined(&session, &[], &args, "brief", &claude, refused).unwrap_err();

    assert_eq!(error.to_string(), "no capsule");
    assert!(!root.join(BOOTSTRAP_DIR).exists());
    assert!(!root.join("started").exists());
}

#[test]
fn a_session_that_ends_without_its_marker_leaves_no_capsule_and_no_receipt() {
    let repo = git_repo(None);
    let root = repo.path();
    let capsule = fake_capsule(root, &[("PATH", "/usr/bin:/bin")]);
    let settings = capsule.settings_path.clone();
    let knowledge = scaffold(root).unwrap();
    let (knowledge_root, store) = crate::context::retrieve::resolve_roots(root).unwrap();
    let docs_root = DocsRoot::default();
    let session = session(root, &docs_root, &knowledge_root, &store);

    let confined = Ok(Confinement::new(root, capsule));
    let args = bootstrap_args(Some("sonnet"), Some("low"));
    let shell = Path::new("/bin/sh");
    run_confined(&session, &[], &args, "brief", shell, confined).unwrap();

    assert!(!Path::new(&settings).exists());
    assert!(!root.join("scratch").exists());
    assert!(!knowledge.root().join(super::RECEIPT_FILENAME).exists());
    let left = std::fs::read_dir(root.join(BOOTSTRAP_DIR)).unwrap().count();
    assert_eq!(left, 0);
}
