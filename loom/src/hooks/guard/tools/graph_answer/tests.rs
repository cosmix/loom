use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tempfile::TempDir;

use super::pattern::{identifier, search_pattern};
use super::{answer, Definition, LOOKUP_BOUND};
use crate::hooks::guard::context::Context;
use crate::hooks::guard::registry;
use crate::hooks::guard::verdict::Verdict;
use crate::parser::shell_lex::parse;

/// The pattern of the first `rg`/`grep` command in `script` that has one.
fn searched(script: &str) -> Option<String> {
    let commands = parse(script).expect("script parses").commands;
    (0..commands.len()).find_map(|index| search_pattern(&commands, index).map(str::to_owned))
}

fn definitions(count: usize) -> Vec<Definition> {
    (1..=count)
        .map(|line| Definition {
            path: "src/billing.rs".to_string(),
            line: line as u32,
            kind: "function".to_string(),
            signature: None,
        })
        .collect()
}

fn one(_: &Path, _: &str, _: usize) -> Option<Vec<Definition>> {
    Some(definitions(1))
}

fn eight(_: &Path, _: &str, _: usize) -> Option<Vec<Definition>> {
    Some(definitions(8))
}

fn nine(_: &Path, _: &str, limit: usize) -> Option<Vec<Definition>> {
    assert_eq!(limit, 9, "the lookup asks for one past the cutoff");
    Some(definitions(9))
}

fn none(_: &Path, _: &str, _: usize) -> Option<Vec<Definition>> {
    Some(Vec::new())
}

fn no_graph(_: &Path, _: &str, _: usize) -> Option<Vec<Definition>> {
    None
}

fn slow(_: &Path, _: &str, _: usize) -> Option<Vec<Definition>> {
    std::thread::sleep(Duration::from_secs(3));
    Some(definitions(1))
}

/// A hook call in a scratch directory whose ledgers live under `dir`.
fn context(dir: &TempDir, tool: &str, input: Value) -> Context<'static> {
    let tmp = dir.path().to_string_lossy().into_owned();
    Context::for_test(
        &[("TMPDIR", tmp.as_str())],
        json!({
            "session_id": "session-1",
            "agent_id": "agent-1",
            "cwd": dir.path(),
            "tool_name": tool,
            "tool_input": input,
        }),
    )
}

fn bash(dir: &TempDir, command: &str) -> Context<'static> {
    context(dir, "Bash", json!({ "command": command }))
}

fn warning(verdict: Verdict) -> String {
    match verdict {
        Verdict::Warn(text) => text,
        _ => panic!("expected an advisory answer"),
    }
}

fn is_allow(verdict: &Verdict) -> bool {
    matches!(verdict, Verdict::Allow)
}

/// Each flag, with the value word it takes, before the pattern and path.
fn skips_value(program: &str, flags: &[&str]) {
    for flag in flags {
        let script = format!("{program} -n {flag} flag_value compute_total src/");
        assert_eq!(
            searched(&script).as_deref(),
            Some("compute_total"),
            "{script}"
        );
    }
}

#[test]
fn every_rg_flag_with_a_value_skips_that_value() {
    skips_value(
        "rg",
        &[
            "-g",
            "-t",
            "-T",
            "-A",
            "-B",
            "-C",
            "-m",
            "-M",
            "-d",
            "-j",
            "-E",
            "-r",
            "--glob",
            "--iglob",
            "--type",
            "--type-not",
            "--type-add",
            "--type-clear",
            "--after-context",
            "--before-context",
            "--context",
            "--max-count",
            "--max-columns",
            "--max-depth",
            "--max-filesize",
            "--threads",
            "--replace",
            "--sort",
            "--sortr",
            "--color",
            "--colors",
            "--encoding",
            "--engine",
            "--pre",
            "--pre-glob",
            "--ignore-file",
            "--path-separator",
            "--context-separator",
            "--dfa-size-limit",
            "--regex-size-limit",
        ],
    );
}

#[test]
fn every_grep_flag_with_a_value_skips_that_value() {
    skips_value(
        "grep",
        &[
            "-A",
            "-B",
            "-C",
            "-m",
            "-d",
            "-D",
            "--after-context",
            "--before-context",
            "--context",
            "--max-count",
            "--directories",
            "--devices",
            "--include",
            "--exclude",
            "--exclude-from",
            "--exclude-dir",
            "--label",
            "--binary-files",
            "--group-separator",
        ],
    );
}

#[test]
fn the_flag_table_is_the_tools_own() {
    // rg -r takes a replacement, grep -r is recursion.
    assert_eq!(searched("rg -r New Old src").as_deref(), Some("Old"));
    assert_eq!(searched("grep -r Old src").as_deref(), Some("Old"));
    // grep -T is a bare flag, rg -T takes a type.
    assert_eq!(
        searched("grep -T compute_total f").as_deref(),
        Some("compute_total")
    );
    assert_eq!(
        searched("rg -T py compute_total f").as_deref(),
        Some("compute_total")
    );
    // rg -E takes an encoding, grep -E is a bare flag.
    assert_eq!(
        searched("grep -E compute_total src").as_deref(),
        Some("compute_total")
    );
    assert_eq!(
        searched("rg -E utf8 compute_total src").as_deref(),
        Some("compute_total")
    );
    assert_eq!(
        searched("rg --sort path compute_total src/").as_deref(),
        Some("compute_total")
    );
}

#[test]
fn a_value_flag_inside_a_short_cluster_takes_its_value() {
    assert_eq!(
        searched("rg -nA3 compute_total src").as_deref(),
        Some("compute_total")
    );
    assert_eq!(
        searched("rg -nA 3 compute_total src").as_deref(),
        Some("compute_total")
    );
    assert_eq!(
        searched("grep -rnm5 compute_total src").as_deref(),
        Some("compute_total")
    );
    assert_eq!(
        searched("rg -ne compute_total src").as_deref(),
        Some("compute_total")
    );
}

#[test]
fn several_patterns_or_a_pattern_file_name_no_single_word() {
    for script in [
        "rg -n -e load_scoped -e persisted_graph src",
        "rg --regexp=load_scoped -e persisted_graph src",
        "grep -rn -e load_scoped -e persisted_graph src",
        "rg --files load_scoped",
        "rg -n -f ids.txt load_scoped",
        "rg -nf ids.txt load_scoped",
        "rg --file=ids.txt load_scoped",
        "grep -rn --file ids.txt load_scoped src",
    ] {
        assert_eq!(searched(script), None, "{script}");
    }
}

#[test]
fn an_explicit_regexp_wins_over_the_first_operand() {
    assert_eq!(
        searched("rg -n src/ -e compute_total").as_deref(),
        Some("compute_total")
    );
    assert_eq!(
        searched("grep --regexp=compute_total -r src").as_deref(),
        Some("compute_total")
    );
    assert_eq!(
        searched("rg -n -- compute_total src/").as_deref(),
        Some("compute_total")
    );
    assert_eq!(
        searched("grep -rn -m5 compute_total src").as_deref(),
        Some("compute_total")
    );
}

#[test]
fn every_definition_keyword_is_stripped() {
    for keyword in [
        "fn",
        "struct",
        "enum",
        "trait",
        "impl",
        "type",
        "mod",
        "def",
        "class",
        "function",
        "interface",
        "func",
        "const",
        "let",
        "var",
    ] {
        for pattern in [
            format!("{keyword} compute_total"),
            format!(r"{keyword}\s+compute_total"),
        ] {
            assert_eq!(identifier(&pattern), Some("compute_total"), "{pattern}");
        }
    }
}

#[test]
fn word_boundaries_and_a_call_paren_are_stripped() {
    for pattern in [
        r"\bcompute_total\b",
        r"compute_total\(",
        "compute_total(",
        r"\bfn\s+compute_total\b",
    ] {
        assert_eq!(identifier(pattern), Some("compute_total"), "{pattern}");
    }
}

#[test]
fn anything_but_one_identifier_is_not_one() {
    for pattern in [
        "compute_total.*failed",
        "loom map",
        "^use ",
        "src/billing.rs",
        "abc",
        "fn",
        "fn compute_total extra",
        "fncompute_total(x)",
        "9lives",
        "compute-total",
    ] {
        assert_eq!(identifier(pattern), None, "{pattern}");
    }
}

#[test]
fn a_pipeline_consumer_searches_nothing() {
    assert_eq!(searched("cat notes.txt | rg compute_total"), None);
    assert_eq!(searched("echo $(ls src) | grep -n compute_total"), None);
    assert_eq!(
        searched("rg -n compute_total src | head -5").as_deref(),
        Some("compute_total")
    );
    assert_eq!(
        searched("cd src && rg compute_total").as_deref(),
        Some("compute_total")
    );
}

#[test]
fn a_command_substitution_up_to_the_pattern_names_no_identifier() {
    // The lexer leaves substitutions out of a word's value, so each of these
    // read as `definitions_of` or `compute_total` before the check.
    assert_eq!(
        searched(r#"rg "$(printf quick_)definitions_of" loom/src"#),
        None
    );
    assert_eq!(searched("rg `printf x`definitions_of loom/src"), None);
    assert_eq!(searched("rg -e \"$(printf x)\"compute_total src/"), None);
    assert_eq!(searched("rg $(printf -- -e) compute_total src/"), None);
    assert_eq!(
        searched("rg compute_total $(git ls-files src)").as_deref(),
        Some("compute_total"),
        "a substitution after the pattern is a path list"
    );
}

#[test]
fn a_defined_identifier_is_answered_once_per_agent() {
    let dir = TempDir::new().expect("tempdir");
    let ctx = bash(&dir, "rg -n 'fn compute_total' src/");

    let text = warning(answer(&ctx, one, LOOKUP_BOUND));

    assert_eq!(
        text,
        "Source graph: compute_total is defined at src/billing.rs:1 (function). Callers and importers: loom map --impact compute_total. This search still runs; rg stays right for literal text."
    );
    assert!(
        is_allow(&answer(&ctx, one, LOOKUP_BOUND)),
        "second answer for the same agent"
    );
}

#[test]
fn the_grep_tool_pattern_is_answered() {
    let dir = TempDir::new().expect("tempdir");
    let ctx = context(
        &dir,
        "Grep",
        json!({ "pattern": r"\bcompute_total\b", "path": "src" }),
    );

    let text = warning(answer(&ctx, eight, LOOKUP_BOUND));

    assert!(
        text.contains("src/billing.rs:1 (function); src/billing.rs:2 (function)"),
        "{text}"
    );
    assert!(text.contains("src/billing.rs:8 (function)."), "{text}");
}

#[test]
fn more_than_eight_or_no_definitions_get_no_answer() {
    let dir = TempDir::new().expect("tempdir");
    for lookup in [nine, none, no_graph] {
        let ctx = bash(&dir, "rg compute_total");
        assert!(is_allow(&answer(&ctx, lookup, LOOKUP_BOUND)));
    }
    // A silent lookup leaves no ledger row: a later answer still comes.
    let ctx = bash(&dir, "rg compute_total");
    assert!(matches!(
        answer(&ctx, eight, LOOKUP_BOUND),
        Verdict::Warn(_)
    ));
}

#[test]
fn a_slow_lookup_is_abandoned_at_the_bound() {
    let dir = TempDir::new().expect("tempdir");
    let ctx = bash(&dir, "rg compute_total");
    let started = Instant::now();

    let verdict = answer(&ctx, slow, Duration::from_millis(50));

    assert!(is_allow(&verdict));
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn unparseable_and_non_search_calls_get_no_answer() {
    let dir = TempDir::new().expect("tempdir");
    for command in [
        "rg 'compute_total",
        "cargo test compute_total",
        "rg 'loom map' src/",
    ] {
        assert!(
            is_allow(&answer(&bash(&dir, command), one, LOOKUP_BOUND)),
            "{command}"
        );
    }
    let read = context(&dir, "Read", json!({ "file_path": "compute_total" }));
    assert!(is_allow(&answer(&read, one, LOOKUP_BOUND)));
}

#[test]
fn only_graph_answer_reads_grep_calls() {
    let graph = registry::find(super::NAME).expect("graph-answer is registered");
    assert!(graph.handles("Bash") && graph.handles("Grep"));
    assert!(!graph.handles("Read"));
    let modern = registry::find("prefer-modern-tools").expect("registered");
    assert!(modern.handles("Bash") && !modern.handles("Grep"));
}

fn one_slowly(_: &Path, _: &str, _: usize) -> Option<Vec<Definition>> {
    std::thread::sleep(Duration::from_millis(300));
    Some(definitions(1))
}

#[test]
fn concurrent_calls_for_one_identifier_answer_once() {
    let dir = TempDir::new().expect("tempdir");
    // Every call counts the ledger before its slow lookup, so all three pass
    // that count; the ledger lock must still let only one of them answer.
    let warnings = std::thread::scope(|scope| {
        let calls: Vec<_> = (0..3)
            .map(|_| {
                scope.spawn(|| {
                    let ctx = bash(&dir, "rg compute_total src/");
                    matches!(answer(&ctx, one_slowly, LOOKUP_BOUND), Verdict::Warn(_))
                })
            })
            .collect();
        calls
            .into_iter()
            .filter_map(|call| call.join().ok())
            .filter(|warned| *warned)
            .count()
    });
    assert_eq!(warnings, 1, "one answer per identifier per agent");
}
