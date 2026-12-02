use std::fs;
use std::os::unix::fs::{symlink, MetadataExt};
use std::path::{Path, PathBuf};

use serde_json::json;
use tempfile::TempDir;

use crate::hooks::guard::context::Context;
use crate::parser::shell_lex::parse;

use super::{current_worktree, track, PathClass, Resolver};

struct Fixture {
    _temp: TempDir,
    root: PathBuf,
    repo: PathBuf,
    wt: PathBuf,
    scratch: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let repo = root.join("repo");
        let wt = repo.join(".worktrees/stage");
        let scratch = root.join("scratch");
        for dir in [
            repo.join(".loom/work"),
            repo.join(".git"),
            repo.join(".worktrees/stage-x/src"),
            repo.join("home"),
            wt.join("web/src"),
            wt.join("a/b"),
            wt.join("doc"),
            wt.join(".loom"),
            root.join("tmpdir"),
            root.join("home"),
            scratch.clone(),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        symlink("../../../.loom/work", wt.join(".loom/work")).unwrap();
        symlink(&scratch, root.join("scratch-link")).unwrap();
        symlink(&repo, root.join("repo-link")).unwrap();
        Self {
            _temp: temp,
            root,
            repo,
            wt,
            scratch,
        }
    }

    fn context(&self, env: &[(&str, &str)]) -> Context<'static> {
        let home = self.root.join("home");
        let tmp = self.root.join("tmpdir");
        let mut vars = vec![
            ("HOME", home.to_str().unwrap()),
            ("TMPDIR", tmp.to_str().unwrap()),
        ];
        vars.extend_from_slice(env);
        Context::for_test(&vars, json!({"cwd": self.wt})).with_process_dir(&self.wt)
    }

    fn substitute(&self, command: &str) -> String {
        command
            .replace("@wt", self.wt.to_str().unwrap())
            .replace("@scratch", self.scratch.to_str().unwrap())
    }

    fn command_dir(&self, command: &str, token: &str) -> Option<PathBuf> {
        let parsed = parse(&self.substitute(command)).unwrap();
        let tracked = track(&self.context(&[]), &parsed);
        let index = parsed
            .commands
            .iter()
            .rposition(|command| command.words.iter().any(|word| word.value == token))?;
        tracked.dir(index).map(Path::to_path_buf)
    }
}

macro_rules! cwd_cases {
    ($($name:ident: $command:literal, $word:literal => $expected:expr;)*) => {$(
        #[test]
        fn $name() {
            let f = Fixture::new();
            let expected: Option<&str> = $expected;
            assert_eq!(f.command_dir($command, $word), expected.map(|path| f.wt.join(f.substitute(path))));
        }
    )*};
}

cwd_cases! {
    cd_and_relative: "cd @wt/web/src && sed -n 1p ../../doc/x.md", "../../doc/x.md" => Some("web/src");
    cd_unexpandable: r#"cd "$X" && cat a"#, "a" => None;
    cd_piped: "cd web | cat ../x", "../x" => None;
    cd_in_subshell: "(cd web && cat x)", "x" => None;
    subshell_taint: "(cd @wt/a/b && :) ; cat ../../x", "../../x" => None;
    substitution_taint: "true;$(cd /a && :);cat ../x", "../x" => None;
    shell_script_taint: "bash -c 'cd @wt/a/b'; cat ../../x", "../../x" => None;
    unverified_stops_at_semi: "cd @wt/missing && :; cat ../../x", "../../x" => None;
    unverified_holds_through_and: "cd @wt/missing && :; cat ../../x", ":" => Some("missing");
    chain_after_unverified_cd: "mkdir -p @scratch/fx2 && cd @scratch/fx2 && git init -q", "git" => Some("@scratch/fx2");
    cd_semi_existing: "cd web; cat x", "x" => Some("web");
    cd_semi_missing: "cd nowhere; cat x", "x" => None;
    cd_and_existing: "cd web && cat x", "x" => Some("web");
    cd_after_and_then_semi: "false && cd web; cat x", "x" => None;
    cd_after_or: "false || cd web && cat x", "x" => None;
    cd_with_option: "cd -P web && cat x", "x" => None;
    cd_dash: "cd - && cat x", "x" => None;
    bare_cd: "cd && cat x", "x" => None;
    pushd_unknown: "pushd web && cat x", "x" => None;
    cd_in_brace_group: "{ cd web; } && cat x", "x" => None;
    before_any_cd: "cat y && cd web && cat x", "y" => Some("");
    unknown_stays_unknown: "cd web | cat q; cd @wt/doc && cat x", "x" => None;
    cdpath_before: "CDPATH=@wt/a; cd web && cat x", "x" => None;
    cdpath_after: "cd web && cat x; echo CDPATH", "x" => Some("web");
    cd_glob: "cd we* && cat x", "x" => None;
    cd_brace: "cd {web,doc} && cat x", "x" => None;
    cd_and_newline: "cd web &&\ncat x", "x" => Some("web");
    unverified_and_newline: "cd @wt/missing &&\n:; cat ../../x", ":" => Some("missing");
    redirected_cd: "cd web >log && cat x", "x" => None;
    redirect_ends_unverified_scope: "cd missing && true >log && cat x", "x" => None;
}

#[test]
fn command_indices_have_no_separator_slot() {
    let f = Fixture::new();
    let result = track(&f.context(&[]), &parse("cd web && cat x").unwrap());
    assert_eq!(result.dirs.len(), 2);
    assert_eq!(result.dir(0), Some(f.wt.as_path()));
    assert_eq!(result.dir(2), None);
}

#[test]
fn absolute_cd_can_establish_a_missing_start_dir() {
    let ctx = Context::for_test(&[], json!({}));
    let tracked = track(&ctx, &parse("cd / && cat x").unwrap());
    assert_eq!(tracked.dir(1), Some(Path::new("/")));
}

#[test]
fn start_from_process_directory() {
    let f = Fixture::new();
    let web = f.wt.join("web");
    for cwd in ["", "web", "/does/not/exist"] {
        let ctx = Context::for_test(&[], json!({"cwd": cwd})).with_process_dir(&web);
        assert_eq!(
            track(&ctx, &parse("cat x").unwrap()).dir(0),
            Some(web.as_path())
        );
    }
}

#[test]
fn payload_start_is_made_physical() {
    let f = Fixture::new();
    let ctx =
        Context::for_test(&[], json!({"cwd": f.wt.join(".loom/work")})).with_process_dir(&f.wt);
    let parsed = parse("cat x").unwrap();
    assert_eq!(
        track(&ctx, &parsed).dir(0),
        Some(f.repo.join(".loom/work").as_path())
    );
}

macro_rules! expansion_cases {
    ($($name:ident: $command:literal => $expected:literal;)*) => {$(
        #[test]
        fn $name() {
            let ctx = Context::for_test(&[], json!({}));
            assert_eq!(track(&ctx, &parse($command).unwrap()).scratch_expand, $expected);
        }
    )*};
}

expansion_cases! {
    expand_prefix_assignment: r#"LOOM_SCRATCH_DIR=/x git -C "$LOOM_SCRATCH_DIR" status"# => false;
    expand_export: r#"export LOOM_SCRATCH_DIR=/x; git -C "$LOOM_SCRATCH_DIR" status"# => false;
    expand_default_assignment: r#": "${LOOM_SCRATCH_DIR:=/x}"; git -C "$LOOM_SCRATCH_DIR" status"# => false;
    expand_plain_read: r#"git -C "$LOOM_SCRATCH_DIR/clone" status"# => true;
    expand_single_quotes: "git -C '$LOOM_SCRATCH_DIR/c' status" => false;
    expand_escaped_dollar: r"git -C \$LOOM_SCRATCH_DIR/c status" => false;
    expand_double_quoted_escape: r#"git -C "\$LOOM_SCRATCH_DIR/c" status"# => false;
    expand_escaped_name: r"git -C $\LOOM_SCRATCH_DIR/c status" => false;
    expand_quoted_dollar: r#"git -C "$"LOOM_SCRATCH_DIR/c status"# => false;
    expand_ansi_c_literal_dollar: "git -C $'$LOOM_SCRATCH_DIR/c' status" => false;
    expand_dot_argument: r#"git -C "$LOOM_SCRATCH_DIR/clone" grep -n foo -- ."# => true;
    expand_source_argument: r#"git -C "$LOOM_SCRATCH_DIR/c" grep source"# => true;
    expand_dot_command: ". ./x && git -C $LOOM_SCRATCH_DIR/c status" => false;
    expand_source_command: "source ./x && git -C $LOOM_SCRATCH_DIR/c status" => false;
    expand_eval_command: "eval x && git -C $LOOM_SCRATCH_DIR/c status" => false;
    expand_builtin_dot: "builtin . ./x && git -C $LOOM_SCRATCH_DIR/c status" => false;
    expand_conditional_dot: "if . ./x; then :; fi && git -C $LOOM_SCRATCH_DIR/c status" => false;
    expand_redirected_dot: ">/dev/null . ./x && git -C $LOOM_SCRATCH_DIR/c status" => false;
    expand_piped_dot: "true | . ./x && git -C $LOOM_SCRATCH_DIR/c status" => false;
    expand_grouped_source: "{ source ./x; } && git -C $LOOM_SCRATCH_DIR/c status" => false;
    expand_mutating_redirect_target: "true >unset; git -C $LOOM_SCRATCH_DIR/c status" => false;
    expand_source_with_redirect: "echo source >out; git -C $LOOM_SCRATCH_DIR/c status" => false;
}

#[test]
fn normalizes_relative_to_tracked_command() {
    let f = Fixture::new();
    let script = "cd @wt/web/src && sed -n 1p ../../doc/x.md";
    let base = f.command_dir(script, "../../doc/x.md").unwrap();
    assert_eq!(
        Resolver::new(&f.context(&[]), false).normalize_path(&base, "../../doc/x.md"),
        Some(f.wt.join("doc/x.md"))
    );
}

#[test]
fn physical_prefixes_and_lexical_tails() {
    let f = Fixture::new();
    let ctx = f.context(&[]);
    let resolver = Resolver::new(&ctx, false);
    for (base, input, output) in [
        (Path::new("/"), "../..", PathBuf::from("/")),
        (&f.wt, ".loom/work/../x", f.repo.join(".loom/x")),
        (
            &f.wt,
            ".loom/work/new/file",
            f.repo.join(".loom/work/new/file"),
        ),
        (&f.wt, "./a//b/.", f.wt.join("a/b")),
        (&f.wt, "~/x", f.root.join("home/x")),
    ] {
        assert_eq!(
            resolver.normalize_path(base, input),
            Some(output),
            "{input}"
        );
    }
}

#[test]
fn unknown_path_expansions() {
    let f = Fixture::new();
    let ctx = f.context(&[]);
    let resolver = Resolver::new(&ctx, false);
    for (base, input) in [
        (f.wt.as_path(), "~user/x"),
        (&f.wt, "$X/y"),
        (&f.wt, "a/`id`"),
        (Path::new(""), "a/b"),
        (Path::new("relative"), "a/b"),
    ] {
        assert_eq!(resolver.normalize_path(base, input), None, "{input}");
    }
}

#[test]
fn scratch_path_expansion_requires_enabled_valid_root_and_boundary() {
    let f = Fixture::new();
    let ctx = f.context(&[("LOOM_SCRATCH_DIR", f.scratch.to_str().unwrap())]);
    for input in ["$LOOM_SCRATCH_DIR/clone", "${LOOM_SCRATCH_DIR}/clone"] {
        assert_eq!(
            Resolver::new(&ctx, true).normalize_path(&f.wt, input),
            Some(f.scratch.join("clone"))
        );
        assert_eq!(
            Resolver::new(&ctx, false).normalize_path(&f.wt, input),
            None
        );
        assert_eq!(
            Resolver::new(&f.context(&[]), true).normalize_path(&f.wt, input),
            None
        );
    }
    let link = f.root.join("scratch-link");
    let linked = f.context(&[("LOOM_SCRATCH_DIR", link.to_str().unwrap())]);
    assert_eq!(
        Resolver::new(&linked, true).normalize_path(&f.wt, "$LOOM_SCRATCH_DIR/c"),
        None
    );
    assert_eq!(
        Resolver::new(&ctx, true).normalize_path(&f.wt, "$LOOM_SCRATCH_DIRX/c"),
        None
    );
}

#[test]
fn classifies_paths_in_order() {
    use PathClass::*;
    let f = Fixture::new();
    let ctx = f.context(&[("LOOM_SCRATCH_DIR", f.scratch.to_str().unwrap())]);
    let resolver = Resolver::new(&ctx, false);
    let work_link = resolver.normalize_path(&f.wt, ".loom/work/x").unwrap();
    for (path, expected) in [
        (f.repo.join(".loom/work/x"), State),
        (work_link, State),
        (f.repo.join(".git/config"), State),
        (f.repo.join(".worktrees/stage-x/src"), Sibling),
        (f.repo.join(".worktrees/stage-x"), Sibling),
        (f.wt.join("web/src/a.ts"), Worktree),
        (f.wt.clone(), Worktree),
        (f.scratch.join("clone"), Scratch),
        (f.root.join("tmpdir/x"), Outside),
        (f.repo.join("README.md"), Outside),
        (f.repo.join(".work/x"), Outside),
    ] {
        assert_eq!(resolver.path_class(&path), expected, "{}", path.display());
    }
}

#[test]
fn rejects_symlink_scratch_and_scratch_inside_the_checkout() {
    let f = Fixture::new();
    for (root, path) in [
        (f.root.join("scratch-link"), f.scratch.join("clone")),
        (f.repo.join("home"), f.repo.join("home/x")),
    ] {
        let ctx = f.context(&[("LOOM_SCRATCH_DIR", root.to_str().unwrap())]);
        assert_eq!(
            Resolver::new(&ctx, false).path_class(&path),
            PathClass::Outside
        );
    }
}

#[test]
fn rejects_scratch_owned_by_another_uid_when_available() {
    let f = Fixture::new();
    let uid = fs::metadata(&f.root).unwrap().uid();
    if let Some(other) = ["/usr", "/etc", "/var"]
        .into_iter()
        .find(|dir| fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir() && meta.uid() != uid))
    {
        let ctx = f.context(&[("LOOM_SCRATCH_DIR", other)]);
        assert_eq!(
            Resolver::new(&ctx, false).path_class(&Path::new(other).join("x")),
            PathClass::Outside
        );
    }
}

#[test]
fn main_checkout_only_includes_outside_class_without_home() {
    let f = Fixture::new();
    let ctx = f.context(&[]);
    let resolver = Resolver::new(&ctx, false);
    for (path, expected) in [
        (f.repo.clone(), true),
        (f.repo.join("README.md"), true),
        (f.repo.join(".loom/work/x"), false),
        (f.wt.join("web/src/a.ts"), false),
        (PathBuf::from("/etc/hostname"), false),
    ] {
        assert_eq!(
            resolver.path_in_main_checkout(&path),
            expected,
            "{}",
            path.display()
        );
    }
    for home in [
        f.repo.clone(),
        f.root.join("repo-link"),
        f.repo.join("home"),
    ] {
        let ctx = f.context(&[("HOME", home.to_str().unwrap())]);
        assert!(!Resolver::new(&ctx, false).path_in_main_checkout(&f.repo.join("README.md")));
    }
}

#[test]
fn inherited_worktree_requires_live_session() {
    let f = Fixture::new();
    let wt = format!("{}/", f.wt.display());
    for (pid, live) in [("", false), ("1", false), ("2", false), ("3", true)] {
        let ctx = Context::for_test(
            &[
                ("LOOM_WORKTREE_PATH", &wt),
                ("LOOM_MAIN_AGENT_PID", pid),
                ("LOOM_STAGE_ID", "stage"),
            ],
            json!({"cwd": f.wt}),
        )
        .with_process_dir(&f.repo)
        .with_live_session(live);
        assert_eq!(current_worktree(&ctx), live.then(|| f.wt.clone()));
    }
}

#[test]
fn rejects_missing_or_non_root_inherited_worktree() {
    let f = Fixture::new();
    for inherited in [f.wt.join("web"), f.repo.join(".worktrees/missing")] {
        let ctx = Context::for_test(
            &[("LOOM_WORKTREE_PATH", inherited.to_str().unwrap())],
            json!({}),
        )
        .with_process_dir(&f.repo)
        .with_live_session(true);
        assert_eq!(current_worktree(&ctx), None);
    }
}

#[test]
fn logical_directory_keeps_containment_through_a_symlink_out_of_the_worktree() {
    let f = Fixture::new();
    let outside = f.root.join("elsewhere/a/b");
    fs::create_dir_all(&outside).unwrap();
    let link = f.wt.join("out");
    symlink(&outside, &link).unwrap();
    for (pwd, expected) in [
        (link.to_str().unwrap(), Some(f.wt.clone())),
        // Relative, and a worktree directory other than the process one.
        ("out", None),
        (f.wt.to_str().unwrap(), None),
    ] {
        let ctx =
            Context::for_test(&[("PWD", pwd)], json!({"cwd": link})).with_process_dir(&outside);
        assert_eq!(current_worktree(&ctx), expected, "{pwd}");
    }
}

#[test]
fn physical_process_location_wins_even_with_payload_outside() {
    let f = Fixture::new();
    let inner = f.wt.join("nested/.worktrees/inner");
    let ctx = Context::for_test(&[], json!({"cwd": "/tmp"}))
        .with_process_dir(inner.join("src"))
        .with_live_session(false);
    assert_eq!(current_worktree(&ctx), Some(inner));
}
