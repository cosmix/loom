use super::super::tests::{refusal, verdict, BARE, BIN, PINNED};
use super::super::{Unparsed, Verdict};

#[test]
fn shell_shape_refusals() {
    for command in [
        format!(r#"loom() {{ "{BIN}" "$@"; }}; {BARE}"#),
        format!("alias loom='{BIN}'; {BARE}"),
        format!("{BIN}-link stage complete build-api"),
        format!("env -u RUSTC_WRAPPER {PINNED}"),
        format!("/usr/bin/env --unset X --unset=Y -i --ignore-environment -- A=b {PINNED}"),
        format!("NAME=value {PINNED}"),
        format!("bash -c '{PINNED}'"),
        format!("sh -lc '{PINNED}'"),
        "$LOOM_BIN stage complete build-api".into(),
        format!("{BIN} STAGE Incomplete build-api"),
        format!("{BIN} stage \"complete\" build-api"),
        format!("{BIN} stage comple\"te\" build-api"),
        format!("{BIN} stage com\\plete build-api"),
        format!("{BIN} stage compl\"\"ete build-api"),
        format!("{BIN} stage com\\\nplete build-api"),
    ] {
        refusal(&command);
    }
    for suffix in [
        " | cat",
        " ; true",
        " && true",
        " > out",
        " &",
        "\ntrue",
        " --force",
        " unexpected",
    ] {
        refusal(&format!("{PINNED}{suffix}"));
    }
    for command in [
        r#"loom stage comple"te" build-api"#,
        "loom stage comple'te' build-api",
        r#"loom stage "complete" build-api"#,
        r#"loom stage co"mpl"ete build-api"#,
        r#"loom "stage" complete build-api"#,
        "LOOM_FORGE=1 loom stage complete build-api",
    ] {
        refusal(command);
    }
    assert_eq!(verdict("loom stage complete build-api \""), Err(Unparsed));
}

#[test]
fn quoted_prose_paths_and_unhandled_wrappers_allow() {
    for command in [
        r#"loom memory note "gotcha: never run loom stage complete early""#,
        "loom memory note 'mistake: stage complete ran before the subagents returned'",
        r#"rg -n "pre_tool_hooks" loom-hooks/loom-control-complete.sh"#,
        "cat loom-hooks/loom-control-complete.sh",
        r#"git commit -m "fix: complete the loom stage guard""#,
        "loom stage list",
        "echo done",
        r#"echo "run loom stage complete later""#,
        "cat docs/loom-stage-complete.md",
        r#"rg "stage complete" loom/"#,
        "sudo loom stage complete build-api",
    ] {
        assert_eq!(verdict(command), Ok(Verdict::Allow), "{command}");
    }
}

#[test]
fn rejection_reason_order() {
    for (command, reason) in [
        (
            format!("sh -c 'X=1 env {PINNED}' | cat"),
            "a shell -c wrapper is not allowed",
        ),
        (
            format!("zsh -cl 'echo ok'; {PINNED}"),
            "a shell -c wrapper is not allowed",
        ),
        (
            format!("X=1 env {PINNED} | cat"),
            "an env wrapper is not allowed",
        ),
        (
            format!("X=1 {PINNED} | cat"),
            "a NAME=value prefix is not allowed",
        ),
        (
            format!("{PINNED} | cat"),
            "pipelines, separators, redirections, backgrounding, and newlines are not allowed",
        ),
        (
            "$LOOM_BIN stage complete build-api".into(),
            "a variable binary path is not allowed",
        ),
        (
            "loom stage complete other-stage".into(),
            "a relative loom path is not allowed",
        ),
        (
            "/fake/loom stage complete build-api".into(),
            "a symlink or other binary is not allowed",
        ),
        (
            format!("{PINNED} extra"),
            "extra flags, arguments, or a different stage id are not allowed",
        ),
        (
            format!("{BIN} stage com\\plete build-api"),
            "quoted, concatenated, escaped, or line-spliced command bytes are not allowed",
        ),
    ] {
        assert_eq!(
            refusal(&command).message,
            format!(" LOOM_CONTROL_ERROR: completion must be one exact pinned command: {PINNED} ({reason})")
        );
    }
}
