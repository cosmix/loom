//! Contracts: the artifact stub check reads source through the shared lexer, so
//! a marker word in a string, an identifier or a prose comment passes; a marker
//! comment or a per-language placeholder body in code fails; and a file type
//! with no scanner gets no stub check while existence and emptiness still apply.

use loom::verify::goal_backward::{verify_artifacts, GapType, VerificationGap};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};
use tempfile::TempDir;

const LIB_RS: &str = r##"//! Tracks the TODO items of a list; it never calls unimplemented! or todo! itself.

pub const HINT: &str = "TODO: wire the docs; todo!() stays out of the code";

#[allow(non_snake_case)]
pub fn TODO_LIST() -> Vec<String> {
    vec![format!("FIXME {}", 1)]
}

pub fn add(a: i32, b: i32) -> i32 {
    a + b
}
"##;

const APP_TS: &str = r##"export const MESSAGE = 'throw new Error("Not implemented")';
export const TODOS = ["write", "ship"];

export function count(): number {
  return TODOS.length;
}
"##;

const RUN_PY: &str = r##"# Runs the TODO app from the command line.
HINT = "raise NotImplementedError"


def run(items):
    return [item.strip() for item in items]
"##;

const MAIN_GO: &str = r##"package main

import "fmt"

const hint = "panic(\"not implemented\")"

func main() {
	fmt.Println(hint)
}
"##;

/// One file per case, each expected to give exactly one stub gap.
const STUB_CASES: &[(&str, &str)] = &[
    (
        "a.rs",
        "pub fn wire() -> u32 {\n    // TODO: wire\n    0\n}\n",
    ),
    ("b.rs", "pub fn total() -> u32 {\n    todo!()\n}\n"),
    ("c.py", "def total(items):\n    raise NotImplementedError\n"),
    ("d.ts", "/* FIXME: later */\nexport const total = 0;\n"),
    (
        "e.ts",
        "export function total(): number {\n  throw new Error(\"Not implemented\");\n}\n",
    ),
    (
        "f.go",
        "package calc\n\nfunc Total() int {\n\tpanic(\"not implemented\")\n}\n",
    ),
    ("g.kt", "fun total(): Int {\n    TODO(\"later\")\n}\n"),
    (
        "h.html",
        "<html>\n<!-- TODO: markup -->\n<body><p>calc</p></body>\n</html>\n",
    ),
    ("i.yaml", "# FIXME: set\nreplicas: 2\nname: web\n"),
    (
        "j.rs",
        "/// TODO(owner): x\npub fn x() -> u32 {\n    1\n}\n",
    ),
];

/// Files of types loom has no scanner for, each holding a marker word.
const UNSCANNED: &[(&str, &str)] = &[
    (
        "notes.txt",
        "TODO: call the vendor about the renewal\nThe meeting moved to Friday.\n",
    ),
    ("data.json", "{\"status\": \"TODO\", \"count\": 3}\n"),
    (
        "README.md",
        "# Calc\n\nFIXME: describe the install steps.\n\nAdds two numbers.\n",
    ),
    (
        "deps.lock",
        "# TODO: regenerate\n[[package]]\nname = \"calc\"\nversion = \"0.1.0\"\n",
    ),
];

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent dir")).expect("create dirs");
    fs::write(path, content).expect("write fixture");
}

fn gaps(root: &Path, pattern: &str) -> Vec<VerificationGap> {
    verify_artifacts(&[pattern.to_string()], root).expect("verify_artifacts")
}

fn describe(gaps: &[VerificationGap]) -> Vec<String> {
    gaps.iter()
        .map(|gap| format!("{:?}: {}", gap.gap_type, gap.description))
        .collect()
}

/// A first line of 200000 `(/[` repetitions: every `/` is a regex-literal
/// candidate, so an unbounded candidate scan turns quadratic on it.
fn big_ts() -> String {
    format!("{}\nconst LABEL = \"TODO: wire\";\n", "(/[".repeat(200_000))
}

#[test]
fn stub_words_in_literals_and_identifiers_pass() {
    let temp = TempDir::new().expect("temp dir");
    let root = temp.path();
    let big = big_ts();
    let files: [(&str, &str); 5] = [
        ("src/lib.rs", LIB_RS),
        ("web/app.ts", APP_TS),
        ("tools/run.py", RUN_PY),
        ("main.go", MAIN_GO),
        ("web/big.ts", &big),
    ];
    for (path, content) in files {
        write(root, path, content);
    }

    let started = Instant::now();
    let mut failures = Vec::new();
    for (path, _) in files {
        let found = gaps(root, path);
        if !found.is_empty() {
            failures.push(format!("{path}: {:?}", describe(&found)));
        }
    }
    let elapsed = started.elapsed();

    assert!(
        failures.is_empty(),
        "marker words in literals, identifiers and prose comments must pass: {failures:#?}"
    );
    assert!(
        elapsed < Duration::from_secs(10),
        "the stub check took {elapsed:?}; regex-literal recognition must stay bounded"
    );
}

#[test]
fn stub_comments_and_placeholder_bodies_fail() {
    let temp = TempDir::new().expect("temp dir");
    let root = temp.path();
    for (path, content) in STUB_CASES {
        write(root, path, content);
    }

    let mut failures = Vec::new();
    for (path, _) in STUB_CASES {
        let found = gaps(root, path);
        let one_stub = found.len() == 1
            && matches!(found[0].gap_type, GapType::ArtifactStub)
            && found[0].description.contains(path);
        if !one_stub {
            failures.push(format!("{path}: {:?}", describe(&found)));
        }
    }

    assert!(
        failures.is_empty(),
        "each marker comment and placeholder body must give one ArtifactStub gap naming its path: {failures:#?}"
    );
}

#[test]
fn file_without_scanner_skips_stub_check() {
    let temp = TempDir::new().expect("temp dir");
    let root = temp.path();
    for (path, content) in UNSCANNED {
        write(root, path, content);
    }
    write(root, "notes2.txt", "");

    let mut failures = Vec::new();
    for (path, _) in UNSCANNED {
        let found = gaps(root, path);
        if !found.is_empty() {
            failures.push(format!("{path}: {:?}", describe(&found)));
        }
    }
    let empty = gaps(root, "notes2.txt");
    if !(empty.len() == 1 && matches!(empty[0].gap_type, GapType::ArtifactEmpty)) {
        failures.push(format!("notes2.txt: {:?}", describe(&empty)));
    }
    let missing = gaps(root, "missing/*.rs");
    if !(missing.len() == 1 && matches!(missing[0].gap_type, GapType::ArtifactMissing)) {
        failures.push(format!("missing/*.rs: {:?}", describe(&missing)));
    }

    assert!(
        failures.is_empty(),
        "a file with no scanner gets no stub check; emptiness and existence still apply: {failures:#?}"
    );
}
