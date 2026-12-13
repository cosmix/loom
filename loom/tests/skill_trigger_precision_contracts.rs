//! Contracts `single-word-alone-stays-silent`, `phrase-two-hits-or-marker-qualify`,
//! `no-zero-match-subprocess` and `hint-is-one-line-with-path`: the installed
//! `skill-trigger.sh`, run against the REAL keyword index the indexer builds
//! from the repository's `skills/`, qualifies a skill only on a phrase, two
//! independent single-word hits, or one name hit beside that skill's own
//! repository marker; spawns `loom hook project-types` only after a keyword
//! hit and the ledger lookup only after a skill qualifies; and prints one line
//! per skill naming the `SKILL.md` installed under its own agent root.
//!
//! Each checkout holds a real `.git` so project discovery stays inside it.
//! Skipped, with the reason printed, only when `python3` cannot be spawned.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use loom::fs::permissions::constants::{
    HOOK_BOUNDED, HOOK_BOUNDED_INPUT, HOOK_READ_DISCIPLINE, HOOK_READ_LEDGER, HOOK_SKILL_TOKENS,
    HOOK_SKILL_TRIGGER,
};
use loom::process::sandbox_probe::skip_unless;
use serde_json::{json, Value};
use tempfile::TempDir;

const HEADER: &str = "SKILL MATCH: skills matching this request (keyword hits shown; \
repo: markers are context, not a reason to load).";

/// The pinned header is the only text besides the skill lines; none of these
/// may appear anywhere in the hook's output.
const FORBIDDEN: [&str; 5] = [
    "in full",
    "loom-skills",
    "All catalogued matches",
    "Skill(skill=",
    "if the task touches",
];

/// Prompts that must name no skill in a checkout without markers: single
/// purged words, groups of purged words of one skill, lone domain names, and
/// the ordinary prompts of report 5.5.
const SILENT_PROMPTS: [&str; 26] = [
    "search",
    "testing",
    "documentation",
    "caching",
    "logging",
    "refactor",
    "diagram",
    "draw",
    "retry",
    "conflict",
    "wiring",
    "flux",
    "search query filtering",
    "refactor rename extract",
    "logging trace warn",
    "documentation guide tutorial",
    "draw diagram flow",
    "commit branch merge",
    "testing expect coverage",
    "kubernetes",
    "docker",
    "search the codebase for where stage status transitions happen",
    "refactor the signal formatter to reduce duplication",
    "check why the caching layer is returning stale entries",
    "update the documentation for the new CLI flag",
    "write unit testing helpers for the parser module",
];

/// Prompts that qualify a skill: by a phrase, by two independent single-word
/// hits, or by a name hit beside the skill's own repository marker.
const QUALIFYING: [(&str, Checkout, &str); 5] = [
    (
        "add structured logging when a worker exits unexpectedly",
        Checkout::Empty,
        "loom-logging-observability",
    ),
    (
        "draw a sequence diagram of the state machine",
        Checkout::Empty,
        "loom-diagramming",
    ),
    ("git rebase conflict", Checkout::Empty, "loom-git-workflow"),
    (
        "configure kubernetes pod disruption budgets",
        Checkout::Empty,
        "loom-kubernetes",
    ),
    ("docker", Checkout::Docker, "loom-docker"),
];

/// A fresh session id per run, so the once-per-session ledger never hides a
/// suggestion one run made from the next.
static RUN: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Checkout {
    Empty,
    Docker,
    Workflows,
}

fn python3_missing(test: &str) -> bool {
    let present = Command::new("python3")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    skip_unless(
        present,
        test,
        "python3 must be spawnable to run the skill-trigger hook",
    )
}

fn write_file(path: &Path, content: &str, mode: u32) {
    fs::create_dir_all(path.parent().expect("file has a parent")).expect("create parent dir");
    fs::write(path, content).expect("write file");
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("chmod file");
}

/// Copy every `skills/<name>/SKILL.md` of the repository into
/// `<root>/loom-skill-catalog` and build the real index with the indexer.
fn build_real_index(root: &Path) {
    let skills = Path::new(env!("CARGO_MANIFEST_DIR")).join("../skills");
    for entry in fs::read_dir(&skills).expect("read repository skills dir") {
        let source = entry.expect("skill dir entry").path().join("SKILL.md");
        if !source.is_file() {
            continue;
        }
        let name = source
            .parent()
            .and_then(Path::file_name)
            .expect("skill dir name");
        let target = root.join("loom-skill-catalog").join(name).join("SKILL.md");
        fs::create_dir_all(target.parent().expect("target parent")).expect("create skill dir");
        fs::copy(&source, &target).expect("copy SKILL.md into the catalog");
    }
    loom::skills::keyword_index::execute_in_agent_dir(root, false).expect("build the real index");
    assert!(
        root.join("hooks/loom/skill-keywords.json").is_file(),
        "index written"
    );
}

/// The hook and its Python helpers in `<root>/hooks/loom`, so the hook
/// resolves its agent root, index and catalog from its own location.
fn install_hook(root: &Path, read_discipline: &str) -> PathBuf {
    let dir = root.join("hooks/loom");
    write_file(&dir.join("_bounded_input.py"), HOOK_BOUNDED_INPUT, 0o644);
    write_file(&dir.join("_skill_tokens.py"), HOOK_SKILL_TOKENS, 0o644);
    write_file(&dir.join("_bounded.sh"), HOOK_BOUNDED, 0o755);
    write_file(&dir.join("_read_ledger.sh"), HOOK_READ_LEDGER, 0o755);
    write_file(&dir.join("_read_discipline.sh"), read_discipline, 0o755);
    let hook = dir.join("skill-trigger.sh");
    write_file(&hook, HOOK_SKILL_TRIGGER, 0o755);
    hook
}

struct Harness {
    _dir: TempDir,
    base: PathBuf,
    home: PathBuf,
    loom_bin: PathBuf,
}

impl Harness {
    /// The real index and hook under `<home>/.claude` and `<home>/.codex`,
    /// with the real ledger library and the built `loom` binary.
    fn new() -> Self {
        Self::with(
            HOOK_READ_DISCIPLINE,
            PathBuf::from(env!("CARGO_BIN_EXE_loom")),
        )
    }

    fn with(read_discipline: &str, loom_bin: PathBuf) -> Self {
        let dir = TempDir::new().expect("create harness dir");
        let base = fs::canonicalize(dir.path()).expect("canonicalize harness dir");
        let home = base.join("home");
        for agent in [".claude", ".codex"] {
            build_real_index(&home.join(agent));
            install_hook(&home.join(agent), read_discipline);
        }
        fs::create_dir_all(base.join("tmp")).expect("create TMPDIR");
        for (name, marker) in [
            ("empty", None),
            ("docker", Some("Dockerfile")),
            ("workflows", Some(".github/workflows/ci.yml")),
        ] {
            let checkout = base.join("checkouts").join(name);
            write_file(&checkout.join(".git/HEAD"), "ref: refs/heads/main\n", 0o644);
            if let Some(marker) = marker {
                write_file(&checkout.join(marker), "# marker\n", 0o644);
            }
        }
        Self {
            _dir: dir,
            base,
            home,
            loom_bin,
        }
    }

    fn agent_root(&self, codex: bool) -> PathBuf {
        self.home.join(if codex { ".codex" } else { ".claude" })
    }

    fn checkout(&self, checkout: Checkout) -> PathBuf {
        let name = match checkout {
            Checkout::Empty => "empty",
            Checkout::Docker => "docker",
            Checkout::Workflows => "workflows",
        };
        self.base.join("checkouts").join(name)
    }

    /// The `additionalContext` the hook printed, or `None` for no output.
    fn run(&self, prompt: &str, codex: bool, checkout: Checkout) -> Option<String> {
        let hook = self.agent_root(codex).join("hooks/loom/skill-trigger.sh");
        let mut command = Command::new("python3");
        command.arg("-B").arg(&hook);
        if codex {
            command.arg("--codex");
        }
        let payload = json!({
            "session_id": format!("contract-run-{}", RUN.fetch_add(1, Ordering::Relaxed)),
            "cwd": self.checkout(checkout).display().to_string(),
            "prompt": prompt,
        });
        let mut child = command
            .env_clear()
            .env("PATH", std::env::var_os("PATH").expect("PATH is set"))
            .env("HOME", &self.home)
            .env("TMPDIR", self.base.join("tmp"))
            .env("LOOM_BIN", &self.loom_bin)
            .current_dir(self.checkout(checkout))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn python3 skill-trigger.sh");
        let mut stdin = child.stdin.take().expect("hook stdin");
        stdin
            .write_all(payload.to_string().as_bytes())
            .expect("write payload");
        drop(stdin);
        context_of(prompt, child.wait_with_output().expect("wait for the hook"))
    }
}

/// The hook exited 0; its `additionalContext`, or `None` for no output.
fn context_of(prompt: &str, output: Output) -> Option<String> {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{prompt:?}: hook failed: {stderr}"
    );
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    if stdout.trim().is_empty() {
        return None;
    }
    for forbidden in FORBIDDEN {
        assert!(
            !stdout.contains(forbidden),
            "{prompt:?} printed {forbidden:?}: {stdout}"
        );
    }
    let value: Value = serde_json::from_str(stdout.trim()).expect("hook prints one JSON object");
    let context = value["hookSpecificOutput"]["additionalContext"].as_str();
    Some(context.expect("additionalContext").to_string())
}

/// The `  - <skill> ...` lines of `context` that name `skill`.
fn lines_for<'a>(context: &'a str, skill: &str) -> Vec<&'a str> {
    let prefix = format!("  - {skill} ");
    context
        .lines()
        .filter(|line| line.starts_with(&prefix))
        .collect()
}

/// `<root>/loom-skill-catalog/<skill>/SKILL.md` as the JSON string the line holds.
fn catalog_path(root: &Path, skill: &str) -> String {
    let path = root.join("loom-skill-catalog").join(skill).join("SKILL.md");
    serde_json::to_string(&path.display().to_string()).expect("path as JSON")
}

#[test]
fn single_word_alone_stays_silent() {
    if python3_missing("single_word_alone_stays_silent") {
        return;
    }
    let harness = Harness::new();
    for codex in [false, true] {
        for prompt in SILENT_PROMPTS {
            let context = harness.run(prompt, codex, Checkout::Empty);
            assert_eq!(
                context, None,
                "{prompt:?} (codex: {codex}) must name no skill"
            );
        }
    }
}

#[test]
fn phrase_two_hits_or_marker_qualify() {
    if python3_missing("phrase_two_hits_or_marker_qualify") {
        return;
    }
    let harness = Harness::new();
    for codex in [false, true] {
        let root = harness.agent_root(codex);
        for (prompt, checkout, skill) in QUALIFYING {
            let context = harness.run(prompt, codex, checkout);
            let context =
                context.unwrap_or_else(|| panic!("{prompt:?} (codex: {codex}) is silent"));
            let lines = lines_for(&context, skill);
            assert_eq!(
                lines.len(),
                1,
                "{prompt:?} (codex: {codex}): one {skill} line: {context}"
            );
            assert!(
                lines[0].contains(&catalog_path(&root, skill)),
                "{prompt:?} (codex: {codex}): the {skill} line lacks its SKILL.md path: {context}"
            );
        }
        for (prompt, checkout) in [
            ("kubernetes", Checkout::Docker),
            ("stage", Checkout::Workflows),
        ] {
            let context = harness.run(prompt, codex, checkout);
            assert_eq!(
                context, None,
                "{prompt:?} (codex: {codex}): a marker is no evidence alone"
            );
        }
    }
}

/// `_read_discipline.sh` stand-in: sourcing it touches `marker`, and its
/// `_loom_ledger_file` prints a ledger path under `dir`.
fn stub_read_discipline(dir: &Path) -> String {
    format!(
        "touch '{marker}'\n_loom_ledger_file() {{ printf '%s\\n' '{ledger}'; }}\n",
        marker = dir.join("ledger-marker").display(),
        ledger = dir.join("ledger/skills.tsv").display(),
    )
}

/// `LOOM_BIN` stand-in: appends its arguments to `calls` and prints `{}`.
fn stub_loom(dir: &Path) -> PathBuf {
    let bin = dir.join("loom-stub");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{calls}'\nprintf '{{}}\\n'\n",
        calls = dir.join("calls").display()
    );
    write_file(&bin, &script, 0o755);
    bin
}

#[test]
fn no_zero_match_subprocess() {
    if python3_missing("no_zero_match_subprocess") {
        return;
    }
    let stubs = TempDir::new().expect("create stub dir");
    let stubs = fs::canonicalize(stubs.path()).expect("canonicalize stub dir");
    let harness = Harness::with(&stub_read_discipline(&stubs), stub_loom(&stubs));
    let (calls, marker) = (stubs.join("calls"), stubs.join("ledger-marker"));
    let cases = [
        (
            "fix the off-by-one bug in line range slicing",
            false,
            0,
            false,
        ),
        ("kubernetes", false, 1, false),
        ("configure kubernetes pod disruption budgets", true, 1, true),
    ];
    for (prompt, prints, project_type_calls, ledger_lookup) in cases {
        let _ = fs::remove_file(&calls);
        let _ = fs::remove_file(&marker);
        let context = harness.run(prompt, false, Checkout::Empty);
        assert_eq!(context.is_some(), prints, "{prompt:?} printed {context:?}");
        if let Some(context) = context {
            assert_eq!(lines_for(&context, "loom-kubernetes").len(), 1, "{context}");
        }
        let recorded = fs::read_to_string(&calls).unwrap_or_default();
        let spawned = recorded
            .lines()
            .filter(|line| *line == "hook project-types")
            .count();
        assert_eq!(
            spawned, project_type_calls,
            "{prompt:?}: project-types calls {recorded:?}"
        );
        assert_eq!(
            recorded.lines().count(),
            spawned,
            "{prompt:?}: other loom calls {recorded:?}"
        );
        assert_eq!(
            marker.exists(),
            ledger_lookup,
            "{prompt:?}: ledger lookup made"
        );
    }
}

/// `context` is the header plus one path line per distinct skill, each
/// pointing into `root` and never into `other`.
fn assert_one_line_per_skill(context: &str, root: &Path, other: &Path, prompt: &str) {
    let mut lines = context.lines();
    assert_eq!(lines.next(), Some(HEADER), "{prompt:?}: header: {context}");
    let mut skills = Vec::new();
    for line in lines {
        let rest = line
            .strip_prefix("  - ")
            .unwrap_or_else(|| panic!("{prompt:?}: stray line {line:?}"));
        let skill = rest.split(' ').next().expect("skill name");
        assert!(
            !skills.contains(&skill),
            "{prompt:?}: {skill} named twice: {context}"
        );
        assert!(
            line.contains(&catalog_path(root, skill)),
            "{prompt:?}: no path: {line}"
        );
        let other = other.display().to_string();
        assert!(
            !line.contains(&other),
            "{prompt:?}: points into the other agent: {line}"
        );
        skills.push(skill);
    }
    assert!(!skills.is_empty(), "{prompt:?}: no skill line: {context}");
}

#[test]
fn hint_is_one_line_with_path() {
    if python3_missing("hint_is_one_line_with_path") {
        return;
    }
    let harness = Harness::new();
    let prompts = [
        (
            "add structured logging when a worker exits unexpectedly",
            Checkout::Empty,
            "loom-logging-observability",
        ),
        ("git rebase conflict", Checkout::Empty, "loom-git-workflow"),
        ("docker", Checkout::Docker, "loom-docker"),
    ];
    for codex in [false, true] {
        let (root, other) = (harness.agent_root(codex), harness.agent_root(!codex));
        for (prompt, checkout, skill) in prompts {
            let context = harness.run(prompt, codex, checkout);
            let context =
                context.unwrap_or_else(|| panic!("{prompt:?} (codex: {codex}) is silent"));
            assert_one_line_per_skill(&context, &root, &other, prompt);
            assert_eq!(lines_for(&context, skill).len(), 1, "{prompt:?}: {context}");
        }
    }
}
