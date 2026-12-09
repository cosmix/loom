use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;

use serde_json::json;
use tempfile::TempDir;

use super::*;

struct Fixture(TempDir);

impl Fixture {
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        fs::create_dir(root.path().join("work")).unwrap();
        Self(root)
    }

    fn config(&self) -> PathBuf {
        self.0.path().join("work/config.toml")
    }

    fn file(&self, name: &str, lines: usize) -> PathBuf {
        let path = self.0.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "text\n".repeat(lines)).unwrap();
        path
    }

    fn install_outline(&self) {
        let path = self.0.path().join("loom");
        fs::write(&path, concat!(
            "#!/bin/sh\n",
            "test \"$LOOM_HOOK_CONTEXT:$1:$2\" = 1:map:--outline || exit 1\n",
            "test -f \"$3\" || exit 1\n",
            "printf 'outline header\\n  L1-L2\\theading\\n... 3 more headings\\ncoverage: markdown headings\\n'\n",
            "printf 'outline stderr\\n' >&2\n",
        )).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }

    fn context(
        &self,
        command: &str,
        stage: &str,
        ancestry: Ancestry,
        agent: &str,
    ) -> Context<'static> {
        let root = self.0.path().to_str().unwrap();
        Context::for_test(
            &[
                ("LOOM_WORK_DIR", &format!("{root}/work")),
                ("LOOM_STAGE_ID", stage),
                ("LOOM_SESSION_ID", "session"),
                ("TMPDIR", root),
                ("LOOM_MAIN_AGENT_PID", "123"),
                ("LOOM_HOOK_PATH", root),
                ("PATH", "/missing"),
                ("CODEX_HOME", &format!("{root}/custom")),
            ],
            json!({"tool_name": "Bash", "tool_input": {"command": command},
                   "session_id": "session", "agent_id": agent, "cwd": "/does-not-exist"}),
        )
        .with_process_dir(root)
        .with_ancestry(ancestry)
    }

    fn run(&self, command: &str, agent: &str) -> Verdict {
        let ctx = self.context(command, "stage", Ancestry::Yes, agent);
        super::super::poll_guard::check(&ctx).unwrap()
    }
}

#[track_caller]
fn warn(verdict: Verdict, text: &str) {
    assert!(
        matches!(&verdict, Verdict::Warn(message) if message.contains(text)),
        "{verdict:?}"
    );
}

#[track_caller]
fn first_read(verdict: Verdict, path: &str) -> Block {
    let Verdict::Block(block) = verdict else {
        panic!("expected first-read block, got {verdict:?}")
    };
    assert_eq!(block.guard, Some("read-discipline"));
    assert_eq!(block.rule, "first-read");
    assert_eq!(block.subject.as_deref(), Some(path));
    assert_eq!(block.tool.as_deref(), Some("Bash"));
    assert!(block
        .message
        .ends_with("Repeating this read is allowed if you need the whole file."));
    block
}

#[test]
fn pinned_outline_blocks_once_and_reads_and_denials_use_shared_ledger_format() {
    let fixture = Fixture::new();
    let file = fixture.file("big.md", 401);
    fixture.install_outline();
    let ctx = fixture.context("cat big.md", "stage", Ancestry::Yes, "agent");
    let reads = session_ledger::ledger_file(&ctx, "reads");
    let denials = session_ledger::ledger_file(&ctx, "read-denials");
    let block = first_read(fixture.run("sleep 30; cat big.md", "agent"), "big.md");
    assert!(block
        .message
        .contains("Outline:   L1-L2\theading\n... 3 more headings"));
    for excluded in [
        "outline header",
        "coverage:",
        "outline stderr",
        "burns a turn",
    ] {
        assert!(!block.message.contains(excluded));
    }
    assert!(!reads.exists());
    assert_eq!(
        session_ledger::count(&denials, paths::absolute(&file).unwrap().as_str()),
        1
    );
    first_read(fixture.run("cat big.md", "second"), "big.md");

    fs::remove_file(fixture.0.path().join("loom")).unwrap();
    assert_eq!(
        fixture.run(&format!("cat '{}'", file.display()), "agent"),
        Verdict::Allow
    );
    let read = fs::read_to_string(reads).unwrap();
    let fields: Vec<_> = read.trim_end().split('\t').collect();
    assert_eq!(&fields[..3], &[file.to_str().unwrap(), "full", "401"]);
    chrono::DateTime::parse_from_rfc3339(fields[3]).unwrap();
}

#[test]
fn first_read_warns_without_a_stage_or_proven_ancestry_or_with_gate_off() {
    let fixture = Fixture::new();
    fixture.file("big.md", 401);
    fixture.install_outline();
    for (stage, ancestry) in [
        ("", Ancestry::Yes),
        ("stage", Ancestry::Unknown),
        ("stage", Ancestry::No),
    ] {
        let ctx = fixture.context("", stage, ancestry, "agent");
        warn(check(&ctx, "big.md", &ReadKind::Full), "Outline:");
        assert!(!session_ledger::ledger_file(&ctx, "read-denials").exists());
    }
    fs::write(
        fixture.config(),
        "deny_enabled = true\n[hooks]\n read_gate \t= false\n[other]\nread_gate = true\n",
    )
    .unwrap();
    assert!(!deny_enabled(&fixture.context(
        "",
        "stage",
        Ancestry::Yes,
        "agent"
    )));
    warn(fixture.run("cat big.md", "agent"), "Outline:");
}

#[test]
fn settings_use_exact_values_within_exact_table_headers() {
    let fixture = Fixture::new();
    let ctx = fixture.context("", "stage", Ancestry::Yes, "agent");
    for (config, expected) in [
        ("[hooks] # comment\ndeny_enabled = true", false),
        ("[hooks]\ndeny_enabled = true # comment", false),
        ("[hooks]\n[other]\ndeny_enabled = true", false),
        ("[hooks]\n\"deny_enabled\" = true", false),
        (" [hooks] \r\n deny_enabled\t=\ttrue \r\n", true),
        ("[hooks]\ndeny_enabled = false\ndeny_enabled=true", true),
    ] {
        fs::write(fixture.config(), config).unwrap();
        assert_eq!(deny_enabled(&ctx), expected, "{config}");
    }
}

#[test]
fn unrecordable_and_full_denial_ledgers_fail_open() {
    let fixture = Fixture::new();
    fixture.file("big.md", 401);
    fixture.install_outline();
    let ctx = fixture.context("", "stage", Ancestry::Yes, "full");
    let full = session_ledger::ledger_file(&ctx, "read-denials");
    for index in 0..MAX_ROWS {
        session_ledger::append(&full, &[&format!("/old/{index}")]);
    }
    let before = fs::read(&full).unwrap();
    warn(fixture.run("cat big.md", "full"), "Outline:");
    assert_eq!(fs::read(&full).unwrap(), before);

    let symlinked = session_ledger::ledger_file(
        &fixture.context("", "stage", Ancestry::Yes, "symlinked"),
        "read-denials",
    );
    symlink(&full, &symlinked).unwrap();
    warn(fixture.run("cat big.md", "symlinked"), "Outline:");
    assert_eq!(fs::read(&full).unwrap(), before);
}

#[test]
fn no_outline_warns_repeatedly_with_a_shell_quoted_path() {
    let fixture = Fixture::new();
    fixture.file("my big.txt", 401);
    let ctx = fixture.context("cat 'my big.txt'", "stage", Ancestry::Yes, "agent");
    for _ in 0..2 {
        warn(
            super::super::poll_guard::check(&ctx).unwrap(),
            r"rg -n '<pattern>' my\ big.txt",
        );
    }
    assert!(!session_ledger::ledger_file(&ctx, "read-denials").exists());
}

#[test]
fn read_exemptions_and_tier_one_guidance_apply_before_rule_one() {
    let fixture = Fixture::new();
    fixture.install_outline();
    for path in [
        "doc/plans/brief.md",
        "doc/loom/knowledge/INDEX.md",
        ".claude/skills/x/SKILL.md",
        ".claude/loom-skill-catalog/x/SKILL.md",
        ".codex/skills/x/SKILL.md",
        ".codex/loom-skill-catalog/x/SKILL.md",
        ".agents/skills/x/SKILL.md",
        "custom/skills/x/SKILL.md",
        "custom/loom-skill-catalog/x/SKILL.md",
        "picture.PNG",
        "document.pdf",
        "archive.zip",
    ] {
        let absolute = fixture.file(path, 500);
        let path = if path.starts_with("custom/") {
            absolute.to_str().unwrap()
        } else {
            path
        };
        for _ in 0..2 {
            assert_eq!(
                fixture.run(&format!("cat '{path}'"), "exempt"),
                Verdict::Allow,
                "{path}"
            );
        }
    }
    fixture.file("doc/loom/knowledge/overview.md", 500);
    for stage in ["", "invalid stage", "stage"] {
        let ctx = fixture.context("", stage, Ancestry::Yes, "agent");
        warn(
            check(&ctx, "doc/loom/knowledge/overview.md", &ReadKind::Full),
            "loom knowledge context --query \"...\"",
        );
    }
    for path in [
        "doc/loom/knowledge/topic/detail.md",
        "other/skills/x/SKILL.md",
    ] {
        fixture.file(path, 500);
        first_read(fixture.run(&format!("cat {path}"), "agent"), path);
    }
    fixture.file("small.txt", 400);
    assert_eq!(fixture.run("cat small.txt", "agent"), Verdict::Allow);
}

#[test]
fn control_paths_are_exempt_by_raw_or_resolved_directory() {
    let fixture = Fixture::new();
    fixture.file("doc/plans/brief.md", 500);
    fixture.install_outline();
    let ctx = fixture
        .context("cat brief.md", "stage", Ancestry::Yes, "agent")
        .with_process_dir(fixture.0.path().join("doc/plans"));
    assert!(paths::gate_exempt(
        &ctx,
        ".loom/work/signal",
        Path::new("/no/signal")
    ));
    assert_eq!(super::super::poll_guard::check(&ctx), Ok(Verdict::Allow));

    let work_file = fixture.file("work/big.txt", 500);
    assert_eq!(
        check(&ctx, work_file.to_str().unwrap(), &ReadKind::Full),
        Verdict::Allow
    );
}

#[test]
fn knowledge_paths_match_under_any_docs_root() {
    for path in [
        "doc/loom/knowledge/INDEX.md",
        "docs/loom/knowledge/INDEX.md",
        "/repo/docs/loom/knowledge/INDEX.md",
    ] {
        assert!(paths::is_index(path), "{path}");
        assert!(
            !paths::is_tier1(path) || path.ends_with("INDEX.md"),
            "{path}"
        );
    }
    assert!(paths::is_tier1("docs/loom/knowledge/overview.md"));
    assert!(!paths::is_tier1("docs/loom/knowledge/topic/detail.md"));
    assert!(!paths::is_index("docs/loom/knowledge/other/INDEX.md"));
}

#[test]
fn plans_exemption_follows_the_exported_docs_root() {
    let exempt = |root: Option<&str>, path: &str| {
        let env: Vec<(&str, &str)> = root
            .map(|root| ("LOOM_DOCS_ROOT", root))
            .into_iter()
            .collect();
        let ctx = Context::for_test(&env, json!({}));
        paths::gate_exempt(&ctx, path, Path::new("/no/such/file"))
    };
    assert!(exempt(Some("docs"), "docs/plans/x.md"));
    assert!(exempt(Some("docs"), "/repo/docs/plans/x.md"));
    assert!(!exempt(Some("docs"), "doc/plans/x.md"));
    assert!(exempt(None, "doc/plans/x.md"));
    assert!(!exempt(None, "docs/plans/x.md"));
    assert!(exempt(Some("../x"), "doc/plans/x.md"));
}

#[test]
fn output_captures_spend_no_denials() {
    let fixture = Fixture::new();
    fixture.file("big.txt", 500);
    fixture.install_outline();
    for (index, suffix) in [
        "| wc -l",
        "| jq .x",
        "|& wc -l",
        "> copy",
        ">> copy",
        ">| copy",
        "1> copy",
        "&> copy",
        "2>/dev/null | wc -l",
        "2>&1 | wc -l",
        "< /dev/null | wc -l",
    ]
    .into_iter()
    .enumerate()
    {
        let agent = format!("agent{index}");
        assert_eq!(
            fixture.run(&format!("cat big.txt {suffix}"), &agent),
            Verdict::Allow,
            "{suffix}"
        );
        first_read(fixture.run("cat big.txt", &agent), "big.txt");
        assert_eq!(fixture.run("cat big.txt", &agent), Verdict::Allow);
    }
    for command in [
        "sed -n '1,$p' big.txt | wc -l",
        "bash -c 'echo a'; cat big.txt | wc -l",
        "bash -c 'cat big.txt | wc -l'",
        "(cat big.txt) > copy",
    ] {
        assert_eq!(
            fixture.run(command, "captured"),
            Verdict::Allow,
            "{command}"
        );
    }
}

#[test]
fn visible_whole_reads_and_cwd_changes_match_shell_forms() {
    let fixture = Fixture::new();
    fixture.file("big.txt", 500);
    fixture.install_outline();
    for (index, command) in [
        "cat big.txt 2>/dev/null",
        "cat big.txt 2>&1",
        "cat big.txt >&2",
        "cat big.txt; echo x",
        "cat big.txt && echo x",
        "cat big.txt || true",
        "cat big.txt &",
        "cat big.txt\necho x | wc -l",
        "cat big.txt '|'",
        "cat big.txt 'a | b'",
        "cat big.txt 'x > y'",
        "echo a | bash -c 'echo b | wc -l'; cat big.txt",
        "cat big.txt && cd sub",
        "sed -n '1,$p' big.txt",
    ]
    .into_iter()
    .enumerate()
    {
        first_read(fixture.run(command, &format!("agent{index}")), "big.txt");
    }
    for command in [
        "cd sub && cat big.txt",
        "cd sub; cat big.txt",
        "pushd sub && cat big.txt",
    ] {
        assert_eq!(fixture.run(command, "moved"), Verdict::Allow);
    }
    let outside = TempDir::new().unwrap();
    let file = outside.path().join("big.txt");
    fs::write(&file, "text\n".repeat(500)).unwrap();
    let command = format!("cd sub && cat '{}'", file.display());
    first_read(fixture.run(&command, "absolute"), file.to_str().unwrap());
}

#[test]
fn bounded_reads_record_ranges_and_head_tail_skip_bytes_and_follows() {
    let fixture = Fixture::new();
    fixture.file("big.txt", 500);
    fixture.install_outline();
    for (index, (prefix, range)) in [
        ("head", "1-10"),
        ("tail", "-10"),
        ("head --lines 20", "1-20"),
        ("head --lines=20", "1-20"),
        ("tail --lines 20", "-20"),
        ("tail --lines=20", "-20"),
        ("head -n 20", "1-20"),
        ("tail -n 20", "-20"),
        ("sed -n '1,30p'", "1-30"),
    ]
    .into_iter()
    .enumerate()
    {
        let agent = format!("range{index}");
        let command = format!("{prefix} big.txt");
        let ctx = fixture.context(&command, "stage", Ancestry::Yes, &agent);
        assert_eq!(fixture.run(&command, &agent), Verdict::Allow);
        let row = fs::read_to_string(session_ledger::ledger_file(&ctx, "reads")).unwrap();
        assert!(row.starts_with(&format!("big.txt\trange\t{range}\t")));
    }
    let ctx = fixture.context("", "stage", Ancestry::Yes, "skip");
    for prefix in [
        "head -c 200",
        "tail -f",
        "tail -F",
        "tail -fn 20",
        "tail -nf",
        "tail -qF",
        "tail -Fn20",
    ] {
        assert_eq!(
            fixture.run(&format!("{prefix} big.txt"), "skip"),
            Verdict::Allow
        );
    }
    assert!(!session_ledger::ledger_file(&ctx, "reads").exists());
}

#[test]
fn sibling_advisory_records_the_shared_hit_and_is_only_issued_once() {
    let fixture = Fixture::new();
    let file = fixture.file("medium.txt", 201);
    let main = fixture.context("", "stage", Ancestry::Yes, "main");
    let sibling = fixture.context("", "stage", Ancestry::Yes, "agent");
    let ledger = session_ledger::ledger_file(&main, "reads");
    session_ledger::append(&ledger, &["medium.txt", "full", "201"]);
    let own = session_ledger::ledger_file(&sibling, "reads");
    symlink(&ledger, own.with_file_name("link.tsv")).unwrap();
    session_ledger::append(
        &own.with_file_name("_hidden.tsv"),
        &["medium.txt", "full", "201"],
    );
    session_ledger::append(
        &own.with_file_name("stale.tsv"),
        &["medium.txt", "full", "201", "2000-01-01"],
    );
    session_ledger::append(
        &own.with_file_name("ranged.tsv"),
        &["medium.txt", "range", "1-201"],
    );
    warn(
        check(&sibling, "medium.txt", &ReadKind::Full),
        "was requested whole by the main agent (an attempt",
    );
    assert_eq!(
        check(&sibling, "medium.txt", &ReadKind::Full),
        Verdict::Allow
    );
    let shared = fs::read_to_string(own.with_file_name("_shared.tsv")).unwrap();
    assert!(shared
        .lines()
        .last()
        .unwrap()
        .starts_with(&format!("{}\t201\t2\t", file.display())));
}

#[test]
fn sibling_advisory_inlines_the_outline_when_one_is_available() {
    let fixture = Fixture::new();
    fixture.file("medium.txt", 201);
    fixture.install_outline();
    let main = fixture.context("", "stage", Ancestry::Yes, "main");
    let sibling = fixture.context("", "stage", Ancestry::Yes, "agent");
    session_ledger::append(
        &session_ledger::ledger_file(&main, "reads"),
        &["medium.txt", "full", "201"],
    );
    let Verdict::Warn(message) = check(&sibling, "medium.txt", &ReadKind::Full) else {
        panic!("expected the sibling advisory");
    };
    assert!(
        message.ends_with(
            "and is unchanged since. Outline:   L1-L2\theading\n... 3 more headings\nRead only the range you need with offset/limit."
        ),
        "{message}"
    );
    assert!(!message.contains("loom map --outline"), "{message}");
}

#[test]
fn a_sibling_hit_on_a_rule_one_read_runs_the_outline_once() {
    let fixture = Fixture::new();
    fixture.file("big.md", 401);
    let log = fixture.0.path().join("outline-calls");
    let stub = fixture.0.path().join("loom");
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\nprintf 'call\\n' >> '{}'\nprintf '  L1-L2\\theading\\n'\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(stub, fs::Permissions::from_mode(0o700)).unwrap();
    let main = fixture.context("", "stage", Ancestry::Yes, "main");
    session_ledger::append(
        &session_ledger::ledger_file(&main, "reads"),
        &["big.md", "full", "401"],
    );
    // Ancestry::No keeps the gate from denying, so rule 1 only warns.
    let sibling = fixture.context("", "stage", Ancestry::No, "agent");
    warn(
        check(&sibling, "big.md", &ReadKind::Full),
        "big.md is 401 lines. Outline:",
    );
    assert_eq!(fs::read_to_string(log).unwrap().lines().count(), 1);
}

#[test]
fn sibling_scan_uses_the_twenty_most_recent_ledgers() {
    use std::fs::FileTimes;
    use std::time::{Duration, SystemTime};

    let fixture = Fixture::new();
    fixture.file("medium.txt", 201);
    let ctx = fixture.context("", "stage", Ancestry::Yes, "agent");
    let own = session_ledger::ledger_file(&ctx, "reads");
    let dir = own.parent().unwrap();
    let oldest = dir.join("oldest.tsv");
    session_ledger::append(&oldest, &["medium.txt", "full", "201"]);
    fs::File::open(&oldest)
        .unwrap()
        .set_times(FileTimes::new().set_modified(SystemTime::now() - Duration::from_secs(60)))
        .unwrap();
    for index in 0..20 {
        session_ledger::append(
            &dir.join(format!("agent{index}.tsv")),
            &["other.txt", "full", "201"],
        );
    }
    assert_eq!(check(&ctx, "medium.txt", &ReadKind::Full), Verdict::Allow);
    assert!(!dir.join("_shared.tsv").exists());
    let second = fixture.context("", "stage", Ancestry::Yes, "second");
    warn(
        check(&second, "medium.txt", &ReadKind::Full),
        "requested whole by agent agent",
    );
}
