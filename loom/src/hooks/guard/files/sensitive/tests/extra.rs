//! Files the user added to the built-in names, in projects of several kinds.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::super::judge::Judge;
use super::super::refusal;
use super::{find, Hit};
use crate::fs::sensitive::SensitiveFiles;
use crate::hooks::guard::context::Context;
use crate::user_config::redirect_user_config;

type Policy = fn() -> SensitiveFiles;

/// A project called `shop` with these files, no repository and no loom state.
pub(super) struct Tree {
    _temp: TempDir,
    pub(super) root: PathBuf,
}

impl Tree {
    pub(super) fn new(files: &[&str]) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap().join("shop");
        fs::create_dir(&root).unwrap();
        let tree = Tree { _temp: temp, root };
        files.iter().for_each(|file| tree.put(file));
        tree
    }

    pub(super) fn put(&self, name: &str) {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "KEY=fake\n").unwrap();
    }

    fn repository(&self, ignored: &str) {
        let git = Command::new("git")
            .args(["init", "-q"])
            .current_dir(&self.root)
            .status();
        assert!(git.unwrap().success());
        fs::write(self.root.join(".gitignore"), ignored).unwrap();
    }

    fn call_in(&self, policy: Policy, dir: Option<&Path>, tool: &str, input: Value) -> Option<Hit> {
        let payload = json!({"tool_name": tool, "tool_input": input, "cwd": dir});
        let path = std::env::var("PATH").unwrap_or_default();
        let ctx = Context::for_test(&[("PATH", &path)], payload);
        find(&ctx, &Judge::new(policy, None)).unwrap_or_else(|_| panic!("does not parse"))
    }

    pub(super) fn call(&self, policy: Policy, tool: &str, input: Value) -> Option<Hit> {
        self.call_in(policy, Some(&self.root), tool, input)
    }

    fn bash(&self, policy: Policy, command: &str) -> Option<Hit> {
        self.call(policy, "Bash", json!({ "command": command }))
    }

    #[track_caller]
    pub(super) fn blocks(&self, policy: Policy, commands: &[&str]) {
        for command in commands {
            assert!(
                self.bash(policy, command).is_some(),
                "must block: {command}"
            );
        }
    }

    #[track_caller]
    pub(super) fn allows(&self, policy: Policy, commands: &[&str]) {
        for command in commands {
            assert_eq!(self.bash(policy, command), None, "must allow: {command}");
        }
    }

    /// The exclusion the refusal of `command` names.
    #[track_caller]
    fn hint(&self, policy: Policy, command: &str) -> String {
        match self.bash(policy, command) {
            Some(Hit::Search { flags, .. }) => flags,
            other => panic!("{command}: {other:?}"),
        }
    }

    /// Following the hint, `command` passes, and really leaves the files out.
    #[track_caller]
    fn passes_with_its_hint(&self, policy: Policy, command: &str) {
        let hint = self.hint(policy, command);
        let retried = format!("{command} {hint}");
        assert_eq!(self.bash(policy, &retried), None, "{retried}");
        let run = Command::new("sh")
            .args(["-c", &format!("{retried} </dev/null")])
            .current_dir(&self.root)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&run.stdout);
        // 127: the search tool is not installed on this host.
        if run.status.code() != Some(127) {
            assert!(text.contains("README.md"), "{retried}: {run:?}");
            assert!(!text.contains("secret"), "{retried}: {text}");
        }
    }
}

fn content(extra: Value) -> Value {
    let mut input = json!({"pattern": "KEY", "output_mode": "content"});
    for (key, value) in extra.as_object().unwrap() {
        input[key] = value.clone();
    }
    input
}

fn listed() -> SensitiveFiles {
    SensitiveFiles::with_lists(&["*.sql.gz", "config/prod.yaml"], &[])
}

/// A Node project with files `listed` closes.
fn node_app() -> Tree {
    let node = Tree::new(&[
        "dump.sql.gz",
        "config/prod.yaml",
        "config/dev.yaml",
        "app.js",
    ]);
    node.repository("");
    node
}

#[test]
fn a_listed_file_is_closed_like_a_built_in_one() {
    let node = node_app();
    let absolute = format!("cat {}/config/prod.yaml", node.root.display());
    node.blocks(
        listed,
        &[
            "cat dump.sql.gz",
            "zcat < dump.sql.gz",
            "cat config/prod.yaml",
            "cat ./config/../config/prod.yaml",
            "cd config && cat prod.yaml",
            "cat config/*",
            "cat c*/prod.*",
            "cat *.gz",
            "cat $DIR/dump.sql.gz",
            "cp config/prod.yaml /tmp/x",
            "cp app.js config/prod.yaml",
            "echo x > config/prod.yaml",
            "git show HEAD:config/prod.yaml",
            "cd config && git show HEAD:config/prod.yaml",
            "git show HEAD:./config/prod.yaml",
            "git diff -- config/prod.yaml",
            "git grep KEY -- config/prod.yaml",
            "node -e \"fs.readFileSync('config/prod.yaml')\"",
            "find . -name '*.sql.gz' -exec zcat {} +",
            "rg KEY config/prod.yaml",
            "rg KEY -g prod.yaml .",
            &absolute,
        ],
    );
    for (tool, key) in [("Read", "file_path"), ("Edit", "file_path")] {
        let hit = node.call(listed, tool, json!({ key: "config/prod.yaml" }));
        assert!(hit.is_some(), "{tool}");
    }
}

#[test]
fn a_call_that_opens_no_listed_file_is_allowed() {
    node_app().allows(
        listed,
        &[
            "cat config/dev.yaml",
            "cat app.js",
            "cp app.js new.sql.gz",
            "ls -l config/prod.yaml",
            "rm dump.sql.gz",
            "git add config/prod.yaml",
            "docker run --env-file config/prod.yaml image",
            "echo x > other.sql.gz",
        ],
    );
}

#[test]
fn a_new_file_of_a_listed_name_may_be_created() {
    let policy = || SensitiveFiles::with_lists(&["*.dump", "secrets/"], &[]);
    let go = Tree::new(&["old.dump", "secrets/db.txt", "main.go"]);
    let write = |path: &str| go.call(policy, "Write", json!({ "file_path": path }));
    let patch = |body: &str| {
        let command = format!("*** Begin Patch\n{body}\n*** End Patch");
        go.call(policy, "apply_patch", json!({ "command": command }))
    };
    for path in ["old.dump", "secrets/db.txt"] {
        assert!(write(path).is_some(), "{path}");
        assert!(patch(&format!("*** Update File: {path}\n@@\n-A\n+B")).is_some());
    }
    for path in ["new.dump", "secrets/new.txt"] {
        assert_eq!(write(path), None, "{path}");
        assert_eq!(patch(&format!("*** Add File: {path}\n+A")), None);
    }
    go.allows(
        policy,
        &["cp main.go secrets/", "cp main.go secrets/new.txt"],
    );
}

#[test]
fn the_allow_list_is_the_exception_to_both() {
    let policy =
        || SensitiveFiles::with_lists(&["*.sql", "secrets/"], &["seed.sql", "secrets/README.md"]);
    let rails = Tree::new(&[
        "db/seed.sql",
        "db/prod.sql",
        "secrets/README.md",
        "secrets/a",
    ]);
    rails.allows(policy, &["cat db/seed.sql", "cat secrets/README.md"]);
    rails.blocks(policy, &["cat db/prod.sql", "cat secrets/a", "cat db/*"]);
}

#[test]
fn a_link_is_judged_by_its_target_then_by_its_own_path() {
    let policy = || SensitiveFiles::with_lists(&["secrets/", "*.dump"], &["ok.dump"]);
    let tree = Tree::new(&["secrets/db.txt", "plain", "ok.dump"]);
    for (target, link) in [
        ("secrets/db.txt", "notes.txt"),
        ("secrets", "shared"),
        ("plain", "x.dump"),
        ("ok.dump", "y.dump"),
    ] {
        symlink(tree.root.join(target), tree.root.join(link)).unwrap();
    }
    tree.blocks(
        policy,
        &[
            "cat notes.txt",
            "cat shared/db.txt",
            "cat x.dump",
            "grep -r KEY shared",
        ],
    );
    tree.allows(policy, &["cat y.dump", "cat plain"]);
}

#[test]
fn a_closed_directory_is_closed_at_any_depth_and_from_inside() {
    for policy in [
        (|| SensitiveFiles::with_lists(&["secrets/"], &[])) as Policy,
        || SensitiveFiles::with_lists(&["secrets/**"], &[]),
        || SensitiveFiles::with_lists(&["shop/deploy/secrets/"], &[]),
    ] {
        let python = Tree::new(&["deploy/secrets/db.txt", "deploy/secrets/eu/api", "app.py"]);
        python.blocks(
            policy,
            &[
                "cat deploy/secrets/db.txt",
                "cat deploy/secrets/eu/api",
                "cat deploy/secrets/*",
                "cat deploy/*/db.txt",
                "cd deploy/secrets && cat db.txt",
                "cd deploy/secrets/eu && cat api",
                "cd deploy/secrets && grep -r KEY",
                "cd deploy/secrets && rg KEY",
                "grep -r KEY deploy/secrets",
                "rg KEY deploy/secrets",
                "cp -r deploy/secrets /tmp/x",
                "cd deploy && git diff secrets",
                "git diff -- deploy/secrets",
                "tar czf x.tgz deploy/secrets",
                "find deploy/secrets -type f -exec cat {} +",
            ],
        );
        python.allows(
            policy,
            &[
                "ls deploy/secrets",
                "find deploy/secrets -type f",
                "cat app.py",
                "cat deploy/new",
            ],
        );
        let grep = |input| python.call(policy, "Grep", input);
        assert!(grep(json!({"pattern": "KEY", "path": "deploy/secrets"})).is_some());
        assert!(grep(content(json!({"path": "deploy"}))).is_some());
        let inside = python.root.join("deploy/secrets");
        let read = json!({"file_path": "db.txt"});
        assert!(python
            .call_in(policy, Some(&inside), "Read", read)
            .is_some());
        assert!(python
            .call_in(policy, Some(&inside), "Grep", content(json!({})))
            .is_some());
    }
}

#[test]
fn an_entry_naming_a_project_holds_there_and_in_its_stage_worktrees() {
    let policy = || SensitiveFiles::with_lists(&["shop/config/prod.yaml"], &[]);
    let stage = ".worktrees/stage-1/config/prod.yaml";
    let tree = Tree::new(&["config/prod.yaml", stage, "other/config/prod.yaml"]);
    tree.repository("");
    tree.blocks(
        policy,
        &[
            "cat config/prod.yaml",
            "cd .worktrees/stage-1 && cat config/prod.yaml",
            "cd other && git show HEAD:config/prod.yaml",
            "cd other && git -C .. show HEAD:config/prod.yaml",
        ],
    );
    tree.allows(policy, &["cat other/config/prod.yaml"]);
}

#[test]
fn a_directory_inside_installed_packages_is_closed() {
    let policy = || SensitiveFiles::with_lists(&["node_modules/acme/keys/", "certs/"], &[]);
    let node = Tree::new(&["node_modules/acme/keys/a", "target/debug/certs/b", "app.js"]);
    node.blocks(
        policy,
        &[
            "cat node_modules/acme/keys/a",
            "cat target/debug/certs/b",
            "grep -r KEY node_modules",
            "grep -r KEY target",
            "grep -r --exclude-dir=target KEY .",
            "grep -r --exclude-dir=node_modules KEY .",
        ],
    );
}

#[test]
fn an_unknown_directory_leaves_the_text() {
    let policy = || SensitiveFiles::with_lists(&["secrets/", "*.dump", "vault"], &[]);
    let tree = Tree::new(&[]);
    let run = |command: &str| tree.call_in(policy, None, "Bash", json!({ "command": command }));
    for command in [
        "cat secrets/db.txt",
        "cat secrets/*",
        "cat a.dump",
        "cat ops/vault",
    ] {
        assert!(run(command).is_some(), "{command}");
    }
    for command in [
        "cat notes.md",
        "make vault",
        "tool vault",
        "rg KEY",
        "ls secrets/a",
    ] {
        assert_eq!(run(command), None, "{command}");
    }
}

/// Projects closed by a basename glob, by slash globs and by a directory.
fn searched() -> [(Tree, Policy); 3] {
    let policies: [Policy; 3] = [
        || SensitiveFiles::with_lists(&["secret*.txt"], &[]),
        || SensitiveFiles::with_lists(&["conf/secret-*.txt", "secret-b.txt"], &[]),
        || SensitiveFiles::with_lists(&["conf/"], &["conf/README.md"]),
    ];
    let files = [
        "conf/secret-a.txt",
        "conf/eu/secret-b.txt",
        "conf/secret-c.txt",
        "README.md",
    ];
    policies.map(|policy| (Tree::new(&files), policy))
}

#[test]
fn a_search_reaching_a_listed_file_is_refused_until_its_hint_is_followed() {
    for (tree, policy) in searched() {
        for command in [
            "rg KEY",
            "rg KEY .",
            "rg --hidden KEY",
            "rg -uu KEY",
            "rg -g '*.md' -g '*.txt' KEY",
            "rg -t txt -t md KEY",
            "grep -rn KEY .",
        ] {
            tree.passes_with_its_hint(policy, command);
        }
    }
}

#[test]
fn the_grep_tool_is_refused_until_its_hint_is_followed() {
    for (tree, policy) in searched() {
        for extra in [
            json!({}),
            json!({"path": "."}),
            json!({"glob": "*.{txt,md}"}),
            json!({"type": "txt"}),
        ] {
            let hit = tree.call(policy, "Grep", content(extra.clone()));
            let Some(Hit::Search { flags, .. }) = hit else {
                panic!("{extra}: {hit:?}");
            };
            let mut retried = extra.clone();
            retried["glob"] = json!(flags.split('\'').nth(1).unwrap());
            assert_eq!(tree.call(policy, "Grep", content(retried)), None, "{flags}");
        }
    }
}

#[test]
fn a_search_that_prints_no_line_of_a_listed_file_is_allowed() {
    for (tree, policy) in searched() {
        tree.allows(
            policy,
            &[
                "rg -l KEY",
                "rg -c KEY",
                "rg -t rust KEY",
                "rg --files",
                "rg --type-list",
                "ls | rg KEY",
            ],
        );
        for input in [
            json!({"pattern": "KEY"}),
            json!({"pattern": "KEY", "output_mode": "count"}),
            content(json!({"type": "rust"})),
        ] {
            assert_eq!(tree.call(policy, "Grep", input.clone()), None, "{input}");
        }
    }
}

#[test]
fn ignored_files_stay_skipped_by_the_searches_that_honour_them() {
    let policy = || SensitiveFiles::with_lists(&["*.dump", "private/"], &[]);
    let tree = Tree::new(&["db/a.dump", "private/b", "main.tf"]);
    tree.repository("*.dump\nprivate/\n");
    tree.allows(policy, &["rg KEY", "rg --hidden KEY ."]);
    assert_eq!(tree.call(policy, "Grep", content(json!({}))), None);
    tree.blocks(
        policy,
        &["rg -u KEY", "rg --no-ignore KEY", "grep -r KEY ."],
    );
}

#[test]
fn without_a_listed_file_a_plain_search_still_passes() {
    let builtin = || SensitiveFiles::with_allow(&[]);
    let unrelated = || SensitiveFiles::with_lists(&["*.dump"], &[]);
    let tree = Tree::new(&["certs/test.pem", "conf/secret-a.txt", "main.tf"]);
    for policy in [builtin as Policy, unrelated] {
        tree.allows(policy, &["rg KEY", "rg --hidden KEY"]);
        assert_eq!(tree.call(policy, "Grep", content(json!({}))), None);
    }
}

#[test]
fn a_followed_link_to_a_closed_directory_is_excluded_by_its_own_name() {
    let policy = || SensitiveFiles::with_lists(&["secrets/"], &[]);
    let tree = Tree::new(&["README.md"]);
    let outside = tree.root.parent().unwrap().join("elsewhere");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("db"), "KEY=secret\n").unwrap();
    symlink(&outside, tree.root.join("secrets")).unwrap();
    tree.allows(policy, &["rg KEY", "grep -r KEY ."]);
    tree.passes_with_its_hint(policy, "rg -L KEY");
    tree.passes_with_its_hint(policy, "grep -R KEY .");
}

/// The planning sessions' guard answers by the same lists.
#[test]
fn the_planning_guard_reads_both_lists() {
    let tree = Tree::new(&[
        "a.sql",
        "seed.sql",
        "conf/prod.yaml",
        "secrets/x",
        "vault/y",
        "main.go",
    ]);
    let config = tree.root.parent().unwrap().join("config.toml");
    let absolute = format!("{}/vault/", tree.root.display());
    let lists = format!(
        "[guard]\nsensitive_files_extra = \"*.sql,conf/prod.yaml,secrets/,{absolute}\"\nsensitive_files_allow = \"seed.sql\"\n"
    );
    fs::write(&config, lists).unwrap();
    let _redirect = redirect_user_config(config);
    let refused = |path: &str| {
        let payload =
            json!({"tool_name": "Read", "tool_input": {"file_path": path}, "cwd": tree.root});
        refusal(&payload, &tree.root).is_some()
    };
    for path in ["a.sql", "conf/prod.yaml", "secrets/x", "vault/y", ".env"] {
        assert!(refused(path), "{path}");
    }
    assert!(!refused("seed.sql") && !refused("main.go"));
}

/// `rg` without a path reads its input; other searches still walk.
#[test]
fn a_search_of_redirected_input_does_not_walk_the_project() {
    let tree = Tree::new(&["dump.sql.gz", "notes.md"]);
    tree.blocks(
        listed,
        &["rg KEY", "rg KEY < dump.sql.gz", "rg KEY . < notes.md"],
    );
    tree.allows(listed, &["rg KEY < notes.md", "rg KEY <<< text"]);
}
