//! What bash runs, compared with what the lexer reports. The lexer may report
//! more commands than bash runs, never fewer.

use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

use super::parse;

/// The exit status the wrapper uses when there is no `bash` on the path.
const NO_BASH: i32 = 97;

/// Run `script` in bash under a memory cap and a deadline, returning the
/// lines it printed, or `None` when there is no bash to run.
pub(super) fn run_bash(script: &str) -> Option<Vec<String>> {
    let wrapper = format!(
        "command -v bash >/dev/null 2>&1 || exit {NO_BASH}; \
         ulimit -v 2000000 2>/dev/null; exec bash --noprofile --norc -c \"$1\""
    );
    let mut command = Command::new("sh");
    command.args(["-c", &wrapper, "sh", script]);
    let output = crate::process::run_bounded_output(&mut command, Duration::from_secs(20), "bash")
        .unwrap_or_else(|error| panic!("run bash: {error:#}"));
    if output.status.code() == Some(NO_BASH) {
        eprintln!("bash not found: skipping the differential run");
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Some(stdout.lines().map(str::to_string).collect())
}

/// The major version of the `bash` on the path, or `None` without one.
fn bash_major() -> Option<u32> {
    static MAJOR: OnceLock<Option<u32>> = OnceLock::new();
    *MAJOR.get_or_init(|| {
        let lines = run_bash("echo \"${BASH_VERSINFO[0]}\"")?;
        lines.first()?.trim().parse().ok()
    })
}

/// `run_bash` where the `bash` on the path is bash 3, else `None`: the
/// caller asserts how bash 3.2 reads `script`, which newer bash reads
/// another way.
pub(super) fn run_bash_3(script: &str) -> Option<Vec<String>> {
    if bash_major() != Some(3) {
        eprintln!("bash on the path is not bash 3: skipping the bash 3.2 run");
        return None;
    }
    run_bash(script)
}

/// Assert that bash prints only `markers` for `script`, and that the lexer
/// reports an `echo <marker>` command for each of them.
pub(super) fn agrees(script: &str, markers: &[&str]) {
    let shown: String = script.chars().take(120).collect();
    for line in run_bash(script).unwrap_or_default() {
        assert!(
            markers.contains(&line.as_str()),
            "bash printed an unexpected line {line:?} for {shown:?}"
        );
    }
    let parsed = parse(script).unwrap_or_else(|error| panic!("parse {shown:?}: {error}"));
    for marker in markers {
        let seen = parsed.commands.iter().any(|command| {
            let words = command.words.iter().map(|word| word.value.as_str());
            words.eq(["echo", marker])
        });
        assert!(seen, "the lexer misses `echo {marker}` in {shown:?}");
    }
}

/// `sh -c '<script>'`, the script single-quoted.
fn sh_c(script: &str) -> String {
    format!("sh -c '{}'", script.replace('\'', r"'\''"))
}

/// `agrees`, after checking that bash really ran the script to its end: an
/// empty output would otherwise pass.
pub(super) fn prints_and_agrees(script: &str, last: &str, markers: &[&str]) {
    if let Some(lines) = run_bash(script) {
        assert_eq!(lines.last().map(String::as_str), Some(last));
    }
    agrees(script, markers);
}

#[test]
fn a_hundred_thousand_byte_script_is_read_whole() {
    let tail = "echo M1";
    let filler = "echo hi;".repeat((100_000 - tail.len()) / "echo hi;".len());
    let padding = " ".repeat(100_000 - tail.len() - filler.len());
    let inner = format!("{filler}{padding}{tail}");
    assert_eq!(inner.len(), 100_000);
    prints_and_agrees(&sh_c(&inner), "M1", &["hi", "M1"]);
}

#[test]
fn four_nested_shells_are_read_to_the_innermost() {
    let script = (0..4).fold("echo M2".to_string(), |script, _| sh_c(&script));
    prints_and_agrees(&script, "M2", &["M2"]);
}
