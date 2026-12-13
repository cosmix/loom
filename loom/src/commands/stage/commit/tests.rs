use super::*;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use crate::models::session::SessionType;
use crate::relay::emit::test_support::{context_for, RelayFixture};
use crate::test_git::{git, TestRepo};

#[derive(Default)]
struct VecSink {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl RelaySink for VecSink {
    fn stdout(&mut self) -> &mut dyn Write {
        &mut self.stdout
    }

    fn stderr(&mut self) -> &mut dyn Write {
        &mut self.stderr
    }
}

pub(super) fn init_repo(root: &Path) {
    TestRepo::builder()
        .seed("a.txt", "base\n", "base")
        .init_in(root);
    git(root, &["config", "core.hooksPath", ".git/hooks"]);
}

fn stage(root: &Path) {
    fs::write(root.join("a.txt"), "changed\n").unwrap();
    git(root, &["add", "a.txt"]);
}

pub(super) fn install_hook(root: &Path, name: &str, script: &str) {
    let path = root.join(".git/hooks").join(name);
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Write `root`'s operator credential, mode 0600.
pub(super) fn write_token(root: &Path) {
    let work = root.join(".loom/work");
    fs::create_dir_all(&work).unwrap();
    let path = work.join("user.token");
    fs::write(&path, "0123456789abcdef0123456789abcdef").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
}

fn relay_fixture() -> RelayFixture {
    let fixture = context_for(SessionType::Stage);
    init_repo(&fixture.cwd);
    fixture
}

fn relay_commit(fixture: &RelayFixture, message: &str, sink: &mut VecSink) -> Result<()> {
    commit_with(
        "stage-a",
        message,
        Some("stage-a"),
        RelayMode::Relay(fixture.context.clone()),
        &fixture.cwd,
        sink,
    )
}

fn ticket(fixture: &RelayFixture) -> crate::relay::Ticket {
    let path = fs::read_dir(&fixture.context.scratch_dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().and_then(|value| value.to_str()) == Some("req"))
        .unwrap();
    crate::relay::Ticket::decode(&fs::read(path).unwrap()).unwrap()
}

fn payload(fixture: &RelayFixture) -> CommitPayload {
    serde_json::from_value(ticket(fixture).payload).unwrap()
}

/// The error an operator-mode commit of `message` in `dir` fails with. `dir`
/// is no repository, so only the message check can word it as
/// `validate_commit_message` does: the hooks fail outside a repository.
fn operator_refusal(dir: &Path, message: &str) -> String {
    let mut sink = VecSink::default();
    let error = commit_with(
        "stage-a",
        message,
        None,
        RelayMode::Operator,
        dir,
        &mut sink,
    )
    .unwrap_err();
    format!("{error:#}")
}

#[test]
fn an_empty_message_is_refused() {
    let temp = TempDir::new().unwrap();
    let mut sink = VecSink::default();

    assert!(commit_with(
        "stage-a",
        "",
        None,
        RelayMode::Operator,
        temp.path(),
        &mut sink
    )
    .is_err());
    let refusal = operator_refusal(temp.path(), "");
    assert!(refusal.contains("the commit message is empty"), "{refusal}");
}

#[test]
fn a_nul_byte_is_refused() {
    let temp = TempDir::new().unwrap();
    let mut sink = VecSink::default();

    assert!(commit_with(
        "stage-a",
        "feat: a\0b",
        None,
        RelayMode::Operator,
        temp.path(),
        &mut sink
    )
    .is_err());
    let refusal = operator_refusal(temp.path(), "feat: a\0b");
    assert!(refusal.contains("contains a NUL byte"), "{refusal}");
}

#[test]
fn an_oversized_message_is_refused() {
    let temp = TempDir::new().unwrap();
    let mut sink = VecSink::default();
    let message = "a".repeat(16 * 1024 + 1);

    assert!(commit_with(
        "stage-a",
        &message,
        None,
        RelayMode::Operator,
        temp.path(),
        &mut sink
    )
    .is_err());
    let refusal = operator_refusal(temp.path(), &message);
    assert!(refusal.contains("the limit is 16384"), "{refusal}");
}

#[test]
fn ai_attribution_is_refused() {
    let temp = TempDir::new().unwrap();
    for message in [
        "feat: change\n\nCo-Authored-By: Claude <noreply@anthropic.com>",
        "feat: change\n\nSigned-off-by: Claude",
        "feat: change\n\nGenerated with Claude Code",
    ] {
        let mut sink = VecSink::default();
        assert!(commit_with(
            "stage-a",
            message,
            None,
            RelayMode::Operator,
            temp.path(),
            &mut sink
        )
        .is_err());
        let refusal = operator_refusal(temp.path(), message);
        assert!(refusal.contains("carries AI attribution"), "{refusal}");
    }
}

#[test]
fn a_plain_message_naming_claude_passes() {
    let fixture = relay_fixture();
    let mut sink = VecSink::default();

    relay_commit(
        &fixture,
        "feat(auth): add the claude login probe",
        &mut sink,
    )
    .unwrap();
    assert_eq!(
        payload(&fixture).message,
        "feat(auth): add the claude login probe\n"
    );
}

#[test]
fn a_stage_id_other_than_the_session_stage_is_refused() {
    let fixture = relay_fixture();
    let mut sink = VecSink::default();

    assert!(commit_with(
        "stage-b",
        "feat: change",
        Some("stage-a"),
        RelayMode::Relay(fixture.context.clone()),
        &fixture.cwd,
        &mut sink
    )
    .is_err());
    assert_eq!(
        fs::read_dir(&fixture.context.scratch_dir).unwrap().count(),
        0
    );
}

#[test]
fn the_payload_carries_the_tree_written_after_a_restaging_pre_commit_hook() {
    let fixture = relay_fixture();
    stage(&fixture.cwd);
    let before = git(&fixture.cwd, &["write-tree"]);
    install_hook(
        &fixture.cwd,
        "pre-commit",
        "#!/bin/sh\nprintf 'hook\\n' >> a.txt\ngit add a.txt\n",
    );
    let mut sink = VecSink::default();

    relay_commit(&fixture, "feat: change", &mut sink).unwrap();
    let request = payload(&fixture);
    assert_eq!(request.expected_tree, git(&fixture.cwd, &["write-tree"]));
    assert_ne!(request.expected_tree, before);
    assert_eq!(
        request.expected_head,
        git(&fixture.cwd, &["rev-parse", "HEAD"])
    );
}

#[test]
fn a_failing_pre_commit_hook_writes_no_ticket() {
    let fixture = relay_fixture();
    install_hook(&fixture.cwd, "pre-commit", "#!/bin/sh\nexit 1\n");
    let mut sink = VecSink::default();

    assert!(relay_commit(&fixture, "feat: change", &mut sink).is_err());
    assert_eq!(
        fs::read_dir(&fixture.context.scratch_dir).unwrap().count(),
        0
    );
}

#[test]
fn a_commit_msg_hook_rewrite_reaches_the_payload() {
    let fixture = relay_fixture();
    install_hook(
        &fixture.cwd,
        "commit-msg",
        "#!/bin/sh\nprintf 'feat: rewritten\\n' > \"$1\"\n",
    );
    let mut sink = VecSink::default();

    relay_commit(&fixture, "feat: original", &mut sink).unwrap();
    assert_eq!(payload(&fixture).message, "feat: rewritten\n");
}

#[test]
fn operator_mode_calls_commit_staged_in_process() {
    let temp = TempDir::new().unwrap();
    init_repo(temp.path());
    git(temp.path(), &["checkout", "-b", "loom/stage-a"]);
    stage(temp.path());
    write_token(temp.path());
    let mut sink = VecSink::default();

    commit_with(
        "stage-a",
        "feat: commit",
        None,
        RelayMode::Operator,
        temp.path(),
        &mut sink,
    )
    .unwrap();
    let head = git(temp.path(), &["rev-parse", "HEAD"]);
    assert_eq!(
        git(temp.path(), &["log", "-1", "--format=%s"]),
        "feat: commit"
    );
    assert_eq!(
        String::from_utf8(sink.stdout).unwrap(),
        format!("committed {head}\n")
    );
}

#[test]
fn no_scratch_commit_is_refused_before_hooks() {
    let temp = TempDir::new().unwrap();
    init_repo(temp.path());
    git(temp.path(), &["checkout", "-b", "loom/stage-a"]);
    stage(temp.path());
    write_token(temp.path());
    install_hook(temp.path(), "pre-commit", "#!/bin/sh\ntouch hook-ran\n");
    let before = git(temp.path(), &["rev-parse", "HEAD"]);
    let mut sink = VecSink::default();

    let error = commit_with(
        "stage-a",
        "feat: commit",
        None,
        RelayMode::NoScratch,
        temp.path(),
        &mut sink,
    )
    .unwrap_err();

    assert!(
        format!("{error:#}").contains("LOOM_SCRATCH_DIR"),
        "{error:#}"
    );
    assert!(!temp.path().join("hook-ran").exists());
    assert_eq!(git(temp.path(), &["rev-parse", "HEAD"]), before);
}

/// A main checkout with a linked worktree `.worktrees/s1`, whose `.loom/work`
/// is the link to the main state root.
fn repo_with_linked_worktree() -> (TempDir, std::path::PathBuf) {
    let temp = TempDir::new().unwrap();
    init_repo(temp.path());
    fs::create_dir_all(temp.path().join(".loom/work")).unwrap();
    let worktree = temp.path().join(".worktrees/s1");
    let path = worktree.to_str().unwrap();
    git(temp.path(), &["worktree", "add", "-b", "loom/s1", path]);
    crate::git::ensure_work_symlink(&worktree, temp.path()).unwrap();
    assert!(worktree.join(".loom/work").is_symlink());
    (temp, worktree)
}

fn proof_refusal(cwd: &Path) -> String {
    let error = operator_proof::require_operator_token(cwd).unwrap_err();
    format!("{error:#}")
}

#[test]
fn a_main_checkout_with_a_token_passes_the_operator_proof() {
    let temp = TempDir::new().unwrap();
    init_repo(temp.path());
    write_token(temp.path());

    operator_proof::require_operator_token(temp.path()).unwrap();
}

#[test]
fn a_worktree_linked_to_the_main_state_root_passes_the_operator_proof() {
    let (temp, worktree) = repo_with_linked_worktree();
    write_token(temp.path());

    operator_proof::require_operator_token(&worktree).unwrap();
}

#[test]
fn a_missing_or_empty_token_fails_the_operator_proof() {
    let temp = TempDir::new().unwrap();
    init_repo(temp.path());
    fs::create_dir_all(temp.path().join(".loom/work")).unwrap();
    assert!(proof_refusal(temp.path()).contains("user.token"));

    fs::write(temp.path().join(".loom/work/user.token"), "").unwrap();
    assert!(proof_refusal(temp.path()).contains("user.token"));
}

#[test]
fn a_worktree_whose_state_link_is_a_directory_fails_the_operator_proof() {
    let (temp, worktree) = repo_with_linked_worktree();
    write_token(temp.path());
    let link = worktree.join(".loom/work");
    fs::remove_file(&link).unwrap();
    fs::create_dir(&link).unwrap();

    assert!(proof_refusal(&worktree).contains("user.token"));
}

#[test]
fn a_planted_nested_state_root_is_not_the_operator_proof() {
    let (_temp, worktree) = repo_with_linked_worktree();
    let sub = worktree.join("sub");
    let planted = sub.join(".loom/work");
    fs::create_dir_all(&planted).unwrap();
    fs::write(planted.join("config.toml"), "").unwrap();
    fs::write(planted.join("user.token"), "forged").unwrap();

    assert!(proof_refusal(&sub).contains("user.token"));
}

#[test]
fn an_unreadable_token_fails_the_operator_proof() {
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let temp = TempDir::new().unwrap();
    init_repo(temp.path());
    write_token(temp.path());
    let token = temp.path().join(".loom/work/user.token");
    fs::set_permissions(&token, fs::Permissions::from_mode(0o000)).unwrap();

    assert!(proof_refusal(temp.path()).contains("user.token"));
}

#[test]
fn the_confirmation_names_request_status_wait() {
    let fixture = relay_fixture();
    let mut sink = VecSink::default();

    relay_commit(&fixture, "feat: change", &mut sink).unwrap();
    let stderr = String::from_utf8(sink.stderr).unwrap();
    assert!(stderr.contains("loom request status") && stderr.contains("--wait 90"));
}

#[test]
fn the_message_is_stripspaced_after_the_hooks() {
    let fixture = relay_fixture();
    install_hook(
        &fixture.cwd,
        "commit-msg",
        "#!/bin/sh\nprintf '   \\n\\n' >> \"$1\"\n",
    );
    let mut sink = VecSink::default();

    relay_commit(&fixture, "feat: clean", &mut sink).unwrap();
    assert_eq!(payload(&fixture).message, "feat: clean\n");
}

/// Whatever `GIT_DIR` the caller exports, the hooks are the ones of the
/// repository the commit is for. Exported in a child process only: this test
/// binary runs raw git in parallel threads.
#[test]
fn hooks_ignore_an_inherited_repository_redirect() {
    const RUN_IN: &str = "LOOM_TEST_RUN_HOOKS_IN";
    if let Some(cwd) = std::env::var_os(RUN_IN) {
        run_hooks(CommitCaller::Session, Path::new(&cwd), "feat: redirected\n").unwrap();
        return;
    }
    let temp = TempDir::new().unwrap();
    let (mine, other) = (temp.path().join("mine"), temp.path().join("other"));
    for (root, marker) in [(&mine, "mine-ran"), (&other, "other-ran")] {
        fs::create_dir(root).unwrap();
        init_repo(root);
        let script = format!(
            "#!/bin/sh\ntouch '{}'\n",
            temp.path().join(marker).display()
        );
        install_hook(root, "pre-commit", &script);
        // Absolute: the fixture's relative path resolves against the working
        // directory, which would run this directory's hook whatever the redirect.
        let hooks = root.join(".git/hooks");
        git(root, &["config", "core.hooksPath", hooks.to_str().unwrap()]);
    }

    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "commands::stage::commit::tests::hooks_ignore_an_inherited_repository_redirect",
        ])
        .env(RUN_IN, &mine)
        .env("GIT_DIR", other.join(".git"))
        .env("GIT_WORK_TREE", &other)
        .status()
        .unwrap();

    assert!(status.success());
    assert!(temp.path().join("mine-ran").exists());
    assert!(!temp.path().join("other-ran").exists());
}

/// A stage worktree with a staged change, as the operator commits it from the
/// host: hooks in the repository, operator token written.
fn operator_stage_worktree() -> (TempDir, std::path::PathBuf, std::path::PathBuf) {
    let temp = TempDir::new().unwrap();
    let repo = temp.path().canonicalize().unwrap().join("repo");
    let worktree = crate::verify::contracts::test_support::contract_worktree(&repo, "s1");
    let hooks = repo.join(".git/hooks");
    git(
        &repo,
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );
    git(&repo, &["config", "user.name", "t"]);
    git(&repo, &["config", "user.email", "t@t.invalid"]);
    crate::git::ensure_work_symlink(&worktree, &repo).unwrap();
    write_token(&repo);
    fs::write(worktree.join("a.txt"), "changed\n").unwrap();
    git(&worktree, &["add", "a.txt"]);
    (temp, repo, worktree)
}

fn operator_commit(worktree: &Path) -> Result<()> {
    let mut sink = VecSink::default();
    commit_with(
        "s1",
        "feat: commit",
        None,
        RelayMode::Operator,
        worktree,
        &mut sink,
    )
}

#[test]
fn the_operator_path_ignores_a_repointed_git_file() {
    let (temp, repo, worktree) = operator_stage_worktree();
    let foreign = temp.path().join("foreign.git");
    let hooks = temp.path().join("foreign-hooks");
    let marker = temp.path().join("foreign-hook-ran");
    let (source, target) = (repo.to_str().unwrap(), foreign.to_str().unwrap());
    git(temp.path(), &["clone", "-q", "--bare", source, target]);
    git(&foreign, &["config", "core.bare", "false"]);
    git(
        &foreign,
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );
    git(&foreign, &["symbolic-ref", "HEAD", "refs/heads/loom/s1"]);
    fs::create_dir(&hooks).unwrap();
    let script = format!("#!/bin/sh\ntouch '{}'\n", marker.display());
    for name in ["pre-commit", "commit-msg"] {
        crate::test_support::write_executable(&hooks.join(name), &script);
    }
    fs::write(worktree.join(".git"), format!("gitdir: {target}\n")).unwrap();

    let outcome = operator_commit(&worktree);

    assert!(!marker.exists(), "a foreign hook ran: {outcome:?}");
    outcome.unwrap();
}

#[test]
fn a_file_the_operator_path_s_pre_commit_hook_adds_stays_staged() {
    let (_temp, repo, worktree) = operator_stage_worktree();
    install_hook(
        &repo,
        "pre-commit",
        "#!/bin/sh\nprintf 'hook\\n' > generated.txt\ngit add generated.txt\n",
    );

    operator_commit(&worktree).unwrap();

    assert_eq!(git(&repo, &["show", "loom/s1:generated.txt"]), "hook");
}
