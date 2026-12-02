use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

use serde_json::json;
use tempfile::TempDir;

use crate::hooks::guard::context::Context;
use crate::parser::shell_lex::parse;
use crate::test_git::TestRepo;

use super::{runs_commit, targets_scratch_only};

const REV_PARSE_STUB: &str = r#"#!/bin/sh
[ "$1" = -C ] && [ "$3" = rev-parse ] || exit 2
[ -z "${GIT_DIR+x}${GIT_WORK_TREE+x}${GIT_COMMON_DIR+x}" ] || exit 2
[ -d "$2/.git" ] || exit 128
case "$4" in
    --git-dir) printf '%s\n' "$2/.git" ;;
    --show-toplevel)
        [ "$5" = --absolute-git-dir ] && [ "$6" = --git-common-dir ] || exit 2
        printf '%s\n' "$2" "$2/.git" .git ;;
    *) exit 2 ;;
esac
"#;

struct Fixture {
    _temp: TempDir,
    root: PathBuf,
    repo: PathBuf,
    wt: PathBuf,
    scratch: PathBuf,
    hook_path: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let repo = root.join("repo");
        let wt = repo.join(".worktrees/st");
        let scratch = root.join("scratch");
        let hook_path = root.join("hook-path");
        for dir in [&wt, &scratch.join("fx/.git"), &hook_path] {
            fs::create_dir_all(dir).unwrap();
        }
        symlink(&repo, scratch.join("link")).unwrap();
        let fixture = Self {
            _temp: temp,
            root,
            repo,
            wt,
            scratch,
            hook_path,
        };
        fixture.install_stub(REV_PARSE_STUB);
        fixture
    }

    fn install_stub(&self, script: &str) {
        let executable = self.hook_path.join("git");
        fs::write(&executable, script).unwrap();
        fs::set_permissions(executable, fs::Permissions::from_mode(0o700)).unwrap();
    }

    fn check(&self, script: &str) -> bool {
        self.check_from(script, &self.wt, &self.scratch, &self.hook_path)
    }

    fn check_from(&self, script: &str, cwd: &Path, scratch: &Path, hook_path: &Path) -> bool {
        let script = script
            .replace("@wt", self.wt.to_str().unwrap())
            .replace("@repo", self.repo.to_str().unwrap())
            .replace("@scratch", self.scratch.to_str().unwrap());
        let ctx = Context::for_test(
            &[
                ("LOOM_SCRATCH_DIR", scratch.to_str().unwrap()),
                ("LOOM_HOOK_PATH", hook_path.to_str().unwrap()),
                ("PATH", "/missing-hook-path"),
            ],
            json!({"cwd": cwd}),
        )
        .with_process_dir(&self.wt);
        targets_scratch_only(&ctx, &parse(&script).unwrap())
    }
}

#[test]
fn commit_recognition_skips_global_option_values() {
    for flag in [
        "-C",
        "-c",
        "--git-dir",
        "--work-tree",
        "--namespace",
        "--attr-source",
        "--config-env",
        "--super-prefix",
    ] {
        for (command, expected) in [
            (format!("git {flag} value commit -qm x"), true),
            (format!("git {flag} commit status"), false),
            (format!("git {flag}; commit"), false),
        ] {
            assert_eq!(
                runs_commit(&parse(&command).unwrap()),
                expected,
                "{command}"
            );
        }
    }
}

#[test]
fn commit_recognition_uses_effective_command_and_stops_at_subcommand() {
    for (command, expected) in [
        ("time /usr/bin/git --no-pager --git-dir=repo commit", true),
        ("sh -c 'git commit'", true),
        ("git commit >log", true),
        ("git status; git commit", true),
        ("git show commit", false),
        ("printf 'git commit'", false),
        ("git $c -qm x", false),
    ] {
        assert_eq!(runs_commit(&parse(command).unwrap()), expected, "{command}");
    }
}

macro_rules! scratch_cases {
    ($($name:ident: $command:literal => $expected:literal;)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(Fixture::new().check($command), $expected, "{}", $command);
        }
    )*};
}

scratch_cases! {
    scratch_cd: "cd @scratch/fx && git add doc && git commit -qm x" => true;
    scratch_variable_cd: r#"cd "$LOOM_SCRATCH_DIR/fx" && git add doc && git commit -qm x"# => true;
    scratch_chain_mkdir_cd_init: "mkdir -p @scratch/fx2 && cd @scratch/fx2 && git init -q && git add doc && git commit -qm x" => true;
    scratch_chain_init_directory: "git init -q @scratch/fx3 && git -C @scratch/fx3 add doc && git -C @scratch/fx3 commit -qm x" => true;
    scratch_chain_redirected_printf: r"cd @scratch/fx && printf 'b\n' > doc/b.md && git add doc && git commit -qm x" => true;
    scratch_init_and_newline: "git init -q @scratch/fx6 &&\ngit -C @scratch/fx6 commit -qm x" => true;
    worktree_commit: "cd @wt && git add doc && git commit -qm x" => false;
    worktree_init: "mkdir -p @wt/fx2 && cd @wt/fx2 && git init -q && git add doc && git commit -qm x" => false;
    unknown_cd: r#"cd "$X" && git commit -qm x"# => false;
    override_cwd: "cd @scratch/fx && git -C @wt commit -qm x" => false;
    repeated_cwd_option: "git -C @scratch/fx -C @wt commit -qm x" => false;
    git_dir_environment: "cd @scratch/fx && GIT_DIR=@repo/.git git commit -qm x" => false;
    git_worktree_option: "cd @scratch/fx && git --work-tree=@wt commit -qm x" => false;
    git_dir_option: "cd @scratch/fx && git --git-dir=@repo/.git commit -qm x" => false;
    git_config_option: "cd @scratch/fx && git -c core.worktree=@wt commit -qm x" => false;
    symlink_leaves_scratch: "cd @scratch/link && git commit -qm x" => false;
    subshell_cd: "(cd @scratch/fx && :); git commit -qm x" => false;
    substitution_cd: "true;$(cd @scratch/fx && :);git commit -qm x" => false;
    spliced_cd: "bash -c 'cd @scratch/fx'; git commit -qm x" => false;
    conditional_missing_cd: "cd @scratch/missing && :; git commit -qm x" => false;
    second_commit_outside: "cd @scratch/fx && git commit -qm x; cd @wt && git commit -qm y" => false;
    fallback_commit_outside: "cd @scratch/fx && git commit -qm x || git -C @wt commit -qm y" => false;
    separate_git_dir: "cd @scratch/fx; git init -q --separate-git-dir=@repo/.git/x && git commit -qm x" => false;
    separate_git_dir_without_dot_git_component: "cd @scratch/fx; git init --separate-git-dir=@repo/store" => false;
    no_init_in_chain: "mkdir -p @scratch/fx4 && cd @scratch/fx4 && git commit -qm x" => false;
    init_in_previous_chain: "mkdir -p @scratch/fx5 && cd @scratch/fx5 && git init -q; git commit -qm x" => false;
    symlink_creation: "ln -s @repo @scratch/new && cd @scratch/new && git init -q && git commit -qm x" => false;
    redirect_to_gitfile: "cd @scratch/fx && printf 'gitdir: x' > .git && git commit -qm x" => false;
    export_git_worktree: "cd @scratch/fx && export GIT_WORK_TREE=@wt && git commit -qm x" => false;
    env_git_dir: "cd @scratch/fx && env GIT_DIR=@repo/.git git commit -qm x" => false;
    unset_session: "unset LOOM_MAIN_AGENT_PID; git status" => false;
    redirected_git: "git -C @scratch/fx commit -qm x > log" => false;
    wrapper_option: "nice -n 1 git -C @scratch/fx commit -qm x" => false;
    wrapper_sudo: "sudo git -C @scratch/fx commit -qm x" => false;
    init_unsafe_option: "git -C @scratch/fx init --bare" => false;
    init_unsafe_target: "git -C @scratch/fx init @scratch/g*" => false;
    init_branch_flags: "git init --quiet -b main @scratch/fx7 && git -C @scratch/fx7 status" => true;
    no_git_command: "cd @scratch/fx && true" => false;
    dynamic_commit: "cd @scratch/fx && c=commit; git $c -qm x" => false;
    loom_stage_commit: "cd @scratch/fx && loom stage commit st -m x" => false;
    loom_stage_commit_after_git: "git -C @scratch/fx status; loom stage commit st -m x" => false;
    loom_stage_complete: "cd @scratch/fx && loom stage complete st" => false;
}

#[test]
fn lookup_uses_hook_path_and_payload_cwd() {
    let f = Fixture::new();
    let script = "git add doc && git commit -qm x";
    let cwd = f.scratch.join("fx");
    assert!(f.check_from(script, &cwd, &f.scratch, &f.hook_path));
    assert!(!f.check_from(script, &cwd, &f.scratch, &f.root.join("missing")));
}

#[test]
fn git_stub_abnormal_exit_proves_neither_repo_nor_missing_repo() {
    let f = Fixture::new();
    f.install_stub("#!/bin/sh\nexit 1\n");
    assert!(!f.check("git init -q @scratch/fx6"));
}

#[test]
fn git_stub_malformed_success_proves_nothing() {
    let f = Fixture::new();
    f.install_stub("#!/bin/sh\nprintf '%s\n' \"$2\"\n");
    assert!(!f.check("git -C @scratch/fx commit -qm x"));
}

#[test]
fn all_three_git_paths_must_stay_inside_scratch() {
    let f = Fixture::new();
    for outside in 0..3 {
        let mut paths = [r#""$2""#, r#""$2/.git""#, r#""$2/.git""#];
        paths[outside] = "/";
        let [top, git_dir, common_dir] = paths;
        f.install_stub(&format!(
            "#!/bin/sh\nprintf '%s\\n' {top} {git_dir} {common_dir}\n"
        ));
        assert!(
            !f.check("git -C @scratch/fx commit -qm x"),
            "path {outside}"
        );
    }
}

#[test]
fn git_stub_timeout_proves_nothing() {
    let f = Fixture::new();
    f.install_stub("#!/bin/sh\nif [ \"$4\" = --git-dir ]; then exit 128; fi\nexec /bin/sleep 10\n");
    assert!(!f.check("git init -q @scratch/fx6"));
}

#[test]
fn rejects_globs_braces_and_escapes_in_targets() {
    let f = Fixture::new();
    for target in [
        "@scratch/g*",
        "@scratch/g?",
        "@scratch/[g]x",
        "@scratch/{gx,gy}",
        r"'@scratch/g\x'",
        r"@scratch/$'\x67x'",
    ] {
        for script in [
            format!("mkdir -p @scratch/gx && cd {target} && git init -q && git commit -qm x"),
            format!("git init -q {target} && git -C {target} commit -qm x"),
        ] {
            assert!(!f.check(&script), "{script}");
        }
    }
}

#[test]
fn literal_dollars_cannot_target_scratch() {
    let f = Fixture::new();
    for target in [
        "'$LOOM_SCRATCH_DIR/fx'",
        r"\$LOOM_SCRATCH_DIR/fx",
        "'${LOOM_SCRATCH_DIR}/fx'",
        r#""\$LOOM_SCRATCH_DIR/fx""#,
        r"$\LOOM_SCRATCH_DIR/fx",
        r#""$"LOOM_SCRATCH_DIR/fx"#,
    ] {
        for script in [
            format!("mkdir -p {target} && git -C {target} commit -qm x"),
            format!("cd {target} && git commit -qm x"),
        ] {
            assert!(!f.check(&script), "{script}");
        }
    }
}

#[test]
fn invalid_scratch_does_not_exempt() {
    let f = Fixture::new();
    for scratch in ["", "relative"] {
        assert!(!f.check_from(
            "cd @scratch/fx && git commit -qm x",
            &f.wt,
            Path::new(scratch),
            &f.hook_path
        ));
    }
}

#[test]
fn add_all_and_attribution_rows_still_target_scratch() {
    let f = Fixture::new();
    assert!(f.check("cd @scratch/fx && git add -A"));
    let script =
        "cd @scratch/fx && git commit -qm x -m 'Co-Authored-By: Example <example@example.com>'";
    assert!(f.check(script));
    assert!(runs_commit(&parse(script).unwrap()));
}

#[test]
fn real_repo_gitfile_cannot_point_outside_scratch() {
    let f = Fixture::new();
    let repo = TestRepo::new();
    let linked = f.scratch.join("gf");
    fs::create_dir(&linked).unwrap();
    repo.git(&[
        "worktree",
        "add",
        "--detach",
        linked.to_str().unwrap(),
        "HEAD",
    ]);
    let executable = which::which("git").unwrap();
    let hook_path = executable.parent().unwrap();
    assert!(f.check_from("git status", repo.path(), repo.path(), hook_path));
    assert!(!f.check_from(
        "cd @scratch/gf && git commit -qm x",
        &f.wt,
        &f.scratch,
        hook_path
    ));
}

#[test]
fn real_repo_enclosing_scratch_requires_init_in_chain() {
    let f = Fixture::new();
    let outer = TestRepo::new();
    let scratch = outer.path().join("scratch");
    fs::create_dir(&scratch).unwrap();
    let executable = which::which("git").unwrap();
    let hook_path = executable.parent().unwrap();
    for (script, expected) in [
        ("mkdir -p $LOOM_SCRATCH_DIR/fx && cd $LOOM_SCRATCH_DIR/fx && git init -q && git add doc && git commit -qm x", true),
        ("cd $LOOM_SCRATCH_DIR && git commit -qm x", false),
        ("mkdir -p $LOOM_SCRATCH_DIR/fy && cd $LOOM_SCRATCH_DIR/fy && git commit -qm x", false),
        ("cd $LOOM_SCRATCH_DIR && git init -q && git commit -qm x", true),
    ] {
        assert_eq!(f.check_from(script, &f.wt, &scratch, hook_path), expected, "{script}");
    }
}
