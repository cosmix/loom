use std::process::Command;

/// Empty `credential.helper` clears all credential programs. Loom runs no
/// network git, so `protocol.allow=never` disables transports by default and
/// `protocol.file.allow=always` keeps local-path clones working for `stage_cache`.
/// `log.showSignature=false` keeps `git log` from running `gpg.program`, and
/// `core.pager=cat` disables the configured pager.
pub(super) const NO_PROGRAM_ARGS: [&str; 10] = [
    "-c",
    "credential.helper=",
    "-c",
    "protocol.allow=never",
    "-c",
    "protocol.file.allow=always",
    "-c",
    "log.showSignature=false",
    "-c",
    "core.pager=cat",
];

/// `GIT_ALLOW_PROTOCOL` backs `protocol.allow=never`: a repository's own
/// `protocol.<name>.allow` outranks that option and would let an `ext::` remote
/// run its command, while the variable outranks all configuration.
pub(super) fn harden_env(command: &mut Command) {
    command
        .env("GIT_ALLOW_PROTOCOL", "file")
        .env("GIT_EDITOR", "true")
        .env("GIT_SEQUENCE_EDITOR", "true")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat");
}

/// Diff options belong after the subcommand and before any pathspecs.
pub(super) fn without_external_diff<'a>(args: &[&'a str]) -> Vec<&'a str> {
    let position = super::subcommand_index(args);
    if !matches!(args.get(position).copied(), Some("diff" | "log" | "show")) {
        return args.to_vec();
    }
    let (head, rest) = args.split_at(position + 1);
    let mut hardened = Vec::with_capacity(args.len() + 2);
    hardened.extend_from_slice(head);
    hardened.extend(["--no-ext-diff", "--no-textconv"]);
    hardened.extend_from_slice(rest);
    hardened
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn diff_options_follow_the_subcommand() {
        assert_eq!(
            without_external_diff(&["diff", "--name-only"]),
            ["diff", "--no-ext-diff", "--no-textconv", "--name-only"]
        );
        assert_eq!(
            without_external_diff(&["-c", "a=b", "log", "-p", "--", "f"]),
            [
                "-c",
                "a=b",
                "log",
                "--no-ext-diff",
                "--no-textconv",
                "-p",
                "--",
                "f"
            ]
        );
        assert_eq!(
            without_external_diff(&["show", "HEAD"]),
            ["show", "--no-ext-diff", "--no-textconv", "HEAD"]
        );
        assert_eq!(
            without_external_diff(&["--no-optional-locks", "diff"]),
            [
                "--no-optional-locks",
                "diff",
                "--no-ext-diff",
                "--no-textconv"
            ]
        );
    }

    #[test]
    fn option_like_pathspecs_stay_after_the_separator() {
        assert_eq!(
            without_external_diff(&["-C", "dir", "diff", "--", "--no-textconv"]),
            [
                "-C",
                "dir",
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--",
                "--no-textconv"
            ]
        );
    }

    #[test]
    fn other_commands_and_global_options_are_unchanged() {
        assert_eq!(without_external_diff(&["status"]), ["status"]);
        assert_eq!(without_external_diff(&["--version"]), ["--version"]);
    }

    #[test]
    fn editors_prompts_and_pager_are_disabled() {
        let mut command = Command::new("git");
        harden_env(&mut command);
        for (key, value) in [
            ("GIT_ALLOW_PROTOCOL", "file"),
            ("GIT_EDITOR", "true"),
            ("GIT_SEQUENCE_EDITOR", "true"),
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GIT_PAGER", "cat"),
        ] {
            assert!(
                command
                    .get_envs()
                    .any(|(k, v)| k == key && v == Some(OsStr::new(value))),
                "expected {key}={value}"
            );
        }
    }
}
