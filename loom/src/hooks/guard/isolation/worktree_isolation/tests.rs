use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::{check, messages, Block, Context, Unparsed, Verdict};
use crate::hooks::guard::entry;

pub(super) struct Fixture {
    _temp: tempfile::TempDir,
    pub(super) root: PathBuf,
    pub(super) repo: PathBuf,
    pub(super) wt: PathBuf,
}

impl Fixture {
    pub(super) fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let repo = root.join("repo");
        let wt = repo.join(".worktrees/stage");
        for path in [
            "a/b",
            "web/src",
            "web/components",
            "scripts",
            "doc",
            "src",
            "loom",
        ] {
            fs::create_dir_all(wt.join(path)).unwrap();
        }
        for path in ["home/.cargo/bin", "scratch/clone", "elsewhere/a/b"] {
            fs::create_dir_all(root.join(path)).unwrap();
        }
        fs::create_dir_all(repo.join("src")).unwrap();
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::create_dir_all(wt.join("shared")).unwrap();
        symlink(repo.join(".git"), wt.join("shared/work")).unwrap();
        fs::create_dir_all(repo.join(".worktrees/other-stage")).unwrap();
        symlink(root.join("elsewhere/a/b"), wt.join("out")).unwrap();
        symlink(repo.join("src"), root.join("src-link")).unwrap();
        symlink(&repo, root.join("scratch/link")).unwrap();
        Self {
            _temp: temp,
            root,
            repo,
            wt,
        }
    }

    pub(super) fn context(
        &self,
        tool: &str,
        cwd: &Path,
        cmd: &str,
        env: &[(&str, &str)],
    ) -> Context<'static> {
        let home = self.root.join("home");
        let mut env_with_home = vec![("HOME", home.to_str().unwrap())];
        env_with_home.extend_from_slice(env);
        Context::for_test(&env_with_home, payload(tool, cwd, cmd)).with_process_dir(&self.wt)
    }

    pub(super) fn verdict(&self, dir: &str, cmd: &str, env: &[(&str, &str)]) -> Verdict {
        let ctx = self.context("Bash", &self.wt.join(dir), cmd, env);
        check(&ctx).unwrap_or_else(|_| panic!("could not parse {cmd:?}"))
    }

    pub(super) fn allow(&self, dir: &str, cmd: &str, env: &[(&str, &str)]) {
        assert_eq!(self.verdict(dir, cmd, env), Verdict::Allow, "{cmd}");
    }

    pub(super) fn block(&self, rule: &str, dir: &str, cmd: &str, env: &[(&str, &str)]) -> Block {
        let verdict = self.verdict(dir, cmd, env);
        let Verdict::Block(block) = verdict else {
            panic!("{cmd}: {verdict:?}");
        };
        assert_eq!(block.rule, rule, "{cmd}");
        block
    }
}

fn payload(tool: &str, cwd: &Path, cmd: &str) -> Value {
    json!({"tool_name":tool,"tool_input":{"command":cmd},"cwd":cwd})
}

#[test]
fn gating_uses_the_process_worktree_or_a_live_inherited_root() {
    let fx = Fixture::new();
    let command = "git -C / status";
    let stale = [("LOOM_STAGE_ID", "stale")];
    let payload = payload("Bash", &fx.wt, command);

    let outside = Context::for_test(&stale, payload.clone()).with_process_dir(&fx.repo);
    assert_eq!(check(&outside), Ok(Verdict::Allow));

    let env = [stale[0], ("LOOM_WORKTREE_PATH", fx.wt.to_str().unwrap())];
    let inherited = || Context::for_test(&env, payload.clone()).with_process_dir(&fx.repo);
    assert_eq!(
        check(&inherited().with_live_session(false)),
        Ok(Verdict::Allow)
    );
    assert!(matches!(
        check(&inherited().with_live_session(true)),
        Ok(Verdict::Block(_))
    ));

    let inside = fx.context("Bash", &fx.repo, command, &stale);
    assert!(matches!(check(&inside), Ok(Verdict::Block(_))));
    let own = fx.context("Bash", &fx.wt, "cat .worktrees/stage/file", &stale);
    assert_eq!(check(&own), Ok(Verdict::Allow));
}

#[test]
fn skips_other_tools_and_empty_commands_and_reports_unparsed() {
    let fx = Fixture::new();
    let broken = "cat \"../../foo";
    assert_eq!(
        check(&fx.context("Read", &fx.wt, broken, &[])),
        Ok(Verdict::Allow)
    );
    assert_eq!(
        check(&fx.context("Bash", &fx.wt, "", &[])),
        Ok(Verdict::Allow)
    );
    assert_eq!(
        check(&fx.context("Bash", &fx.wt, broken, &[])),
        Err(Unparsed)
    );
}

#[test]
fn entry_prints_the_banner_and_records_one_git_override_row() {
    let fx = Fixture::new();
    let ledger = fx.root.join("ledger");
    fs::create_dir(&ledger).unwrap();
    let command = "git -C / status";
    let pid = std::process::id().to_string();
    let env = |key: &str| match key {
        "LOOM_WORK_DIR" => Some(ledger.display().to_string()),
        "LOOM_STAGE_ID" => Some("stage".to_string()),
        "LOOM_SESSION_ID" => Some("fixture".to_string()),
        "LOOM_WORKTREE_PATH" => Some(fx.wt.display().to_string()),
        "LOOM_MAIN_AGENT_PID" => Some(pid.clone()),
        "PATH" => Some("/usr/bin:/bin".to_string()),
        _ => None,
    };
    let input = payload("Bash", &fx.wt, command).to_string();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = entry::run(
        "worktree-isolation",
        std::io::Cursor::new(input),
        &env,
        &mut out,
        &mut err,
    );
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert_eq!(
        String::from_utf8(err).unwrap(),
        format!(
            "[worktree-isolation/git-override]{}",
            messages::git_override().message
        )
    );
    let ledger = fs::read_to_string(ledger.join("heartbeat/stage.blocks.jsonl")).unwrap();
    let row: Value = serde_json::from_str(&ledger).unwrap();
    assert_eq!(ledger.lines().count(), 1);
    assert_eq!(row["guard"], "worktree-isolation");
    assert_eq!(row["rule"], "git-override");
    assert_eq!(row["tool"], "Bash");
    assert_eq!(row["subject"], command);
}

#[test]
fn entry_blocks_a_payload_without_a_tool_name() {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = entry::run(
        "worktree-isolation",
        &b"{}"[..],
        &|_| None,
        &mut out,
        &mut err,
    );
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(err.starts_with(b"[worktree-isolation/bad-payload]"));
}

#[test]
fn plain_commands_and_quoted_prose_are_allowed() {
    let fx = Fixture::new();
    for cmd in [
        "echo 'import x from \"../../../src/y\"'",
        "~/.claude/hooks/loom/codex-forward.sh task \"Update the chart loaders.\nimport { computeQuantiles } from '../../../src/data/atlas/quantiles';\nimport { decodeAdmin1Overlay } from '../../../src/data/admin1';\nWire both into the loader module.\" --model gpt-6.1-terra --effort xhigh --write",
        "loom memory note \"a relative import like ../../../src/data/atlas/foo is bad\"",
        "cat .worktrees/stage/src/main.rs", "cat src/main.rs", "cargo build", "cargo test",
        "git status", "git add src/main.rs", "git commit -m 'test'", "ls -la", "pwd",
        "cat file.txt", "rg pattern src/",
        "git commit -m \"Add .worktrees/ to .gitignore\"",
        "git commit -m \"Use git -C for directory changes\"",
        "git commit -m \"Fixed ../../path issue\"",
        "cat <<EOF\ngit -C ../other status\n../../escape\n.worktrees/other-stage/\nEOF",
        "cat <<'EOF'\ngit -C ../other status\n../../escape\n.worktrees/other-stage/\nEOF",
        "cat <<'EOF'\n    EOF\ncat ../../still-in-body\nEOF",
        r#"cat "..\..\file.txt""#, r"cat ..\..\file.txt",
    ] {
        fx.allow("", cmd, &[]);
    }
    fx.allow("src", "cat ../file.txt", &[]);
}
