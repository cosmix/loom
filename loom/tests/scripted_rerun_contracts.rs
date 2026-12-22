//! Contract tests for stage adapters-scripted: the bun-test, mocha, node-test, minitest, rspec
//! and unittest adapters name the failed tests of a run and narrow the criterion to them.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use loom::testrun::command::shell_word;
use loom::testrun::rerun::{narrowed_command, sole_runner_invocation};
use loom::testrun::{classify, registry, RunOutcome, RunOutput, TestRunnerAdapter};
use regex::Regex;
use tempfile::TempDir;

/// The name of the recorded `failed/pattern` tests, without a class or describe prefix.
const PATTERN_NAME: &str = "adds (2 + 2) [x] $1 ^a|b.c*";
const STUB_ID: &str = "test_fixture.FixtureTests.test_beta_fails";

/// The captured streams and exit code of one run.
struct Run {
    stdout: String,
    stderr: String,
    exit_code: Option<i32>,
}

impl Run {
    fn output(&self) -> RunOutput<'_> {
        RunOutput {
            stdout: &self.stdout,
            stderr: &self.stderr,
            exit_code: self.exit_code,
        }
    }
}

fn fixture_path(adapter: &str, file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/testrun/fixtures")
        .join(adapter)
        .join(file)
}

/// The run recorded for `adapter` as `scenario`.
fn recorded(adapter: &str, scenario: &str) -> Run {
    let read = |extension: &str| {
        let path = fixture_path(adapter, &format!("{scenario}.{extension}"));
        let bytes =
            fs::read(&path).unwrap_or_else(|error| panic!("reading {}: {error}", path.display()));
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let exit_code = read("meta")
        .lines()
        .find_map(|line| line.strip_prefix("exit:"))
        .and_then(|code| code.trim().parse().ok());
    assert!(
        exit_code.is_some(),
        "{adapter}/{scenario} records no exit code"
    );
    Run {
        stdout: read("stdout"),
        stderr: read("stderr"),
        exit_code,
    }
}

fn adapter(name: &str) -> &'static dyn TestRunnerAdapter {
    registry::by_name(name).unwrap_or_else(|| panic!("no adapter named {name}"))
}

fn words(command: &str) -> Vec<String> {
    command.split_whitespace().map(str::to_string).collect()
}

/// The failed test each scripted adapter's own `one-fail` and `suite` runs record.
const OWN_FAILURES: [(&str, &str); 6] = [
    ("bun-test", "beta_fails"),
    ("mocha", "beta_fails"),
    ("node-test", "beta_fails"),
    ("minitest", "FixtureTest#test_beta_fails"),
    ("rspec", "Widget rejects an invalid value"),
    ("unittest", STUB_ID),
];

const OTHER_RUNNERS: [&str; 6] = [
    "cargo-test",
    "cargo-nextest",
    "go-test",
    "pytest",
    "vitest",
    "jest",
];

#[test]
fn scripted_foreign_failures_name_nothing() {
    for (name, own_failure) in OWN_FAILURES {
        let reader = adapter(name);
        for scenario in ["one-fail", "suite"] {
            // The control: a reader that names nothing at all proves nothing below.
            assert_eq!(
                reader.failed_tests(&recorded(name, scenario).output()),
                Some(vec![own_failure.to_string()]),
                "{name} on its own {scenario}"
            );
            let scripted = OWN_FAILURES.iter().map(|(other, _)| *other);
            for other in OTHER_RUNNERS.into_iter().chain(scripted) {
                if other == name {
                    continue;
                }
                assert_eq!(
                    reader.failed_tests(&recorded(other, scenario).output()),
                    None,
                    "{name} read {other}/{scenario} as its own failures"
                );
            }
        }
    }
}

/// Where a narrowed argv carries its name pattern.
enum Selector {
    /// The word after this flag.
    After(&'static str),
    /// The rest of the word starting with this prefix.
    Prefix(&'static str),
    /// The word after this flag, written `/pattern/`.
    Slashed(&'static str),
}

/// The one name pattern `argv` carries, compiled.
fn selector_regex(argv: &[String], selector: &Selector) -> Regex {
    let carried: Vec<&str> = match selector {
        Selector::Prefix(prefix) => argv
            .iter()
            .filter_map(|word| word.strip_prefix(prefix))
            .collect(),
        Selector::After(flag) | Selector::Slashed(flag) => argv
            .windows(2)
            .filter(|pair| pair[0] == *flag)
            .map(|pair| pair[1].as_str())
            .collect(),
    };
    let [word] = carried.as_slice() else {
        panic!("expected one pattern word in {argv:?}");
    };
    let pattern = match selector {
        Selector::Slashed(_) => word
            .strip_prefix('/')
            .and_then(|rest| rest.strip_suffix('/'))
            .unwrap_or_else(|| panic!("{word} is not written /pattern/")),
        _ => word,
    };
    Regex::new(pattern).unwrap_or_else(|error| panic!("{pattern}: {error}"))
}

/// Narrow `command` to `failed` and return the pattern the result selects by, checking that
/// every word of the command is still there, in order.
fn narrowed_selector(name: &str, command: &str, failed: &str, selector: &Selector) -> Regex {
    let runner = adapter(name);
    let argv = words(command);
    assert!(
        runner.recognizes(&argv),
        "{name} does not recognise {command}"
    );
    let narrowed = runner
        .failed_only_argv(&argv, &[failed.to_string()])
        .unwrap_or_else(|| panic!("{name} did not narrow {command} to {failed}"));
    let mut rest = narrowed.iter();
    for word in &argv {
        assert!(
            rest.any(|kept| kept == word),
            "{name} dropped or moved {word}: {narrowed:?}"
        );
    }
    selector_regex(&narrowed, selector)
}

#[test]
fn scripted_names_with_pattern_characters_select_only_themselves() {
    let (class_name, group_name) = (
        format!("NamesTest#test_{PATTERN_NAME}"),
        format!("Names {PATTERN_NAME}"),
    );
    let node_flag = Selector::Prefix("--test-name-pattern=");
    #[rustfmt::skip]
    let cases = [
        ("bun-test", "bun test names.test.js", PATTERN_NAME, Selector::After("-t"), 2),
        ("node-test", "node --test names.test.js", PATTERN_NAME, node_flag, 2),
        ("mocha", "mocha names.test.js", PATTERN_NAME, Selector::After("--grep"), 1),
        ("minitest", "ruby -Itest test/names_test.rb", &class_name, Selector::Slashed("-n"), 2),
        ("rspec", "rspec spec/names_spec.rb", &group_name, Selector::After("-E"), 1),
    ];
    for (name, command, failed, selector, count) in &cases {
        let named = adapter(name)
            .failed_tests(&recorded(name, "failed/pattern").output())
            .unwrap_or_else(|| panic!("{name} named no failed test"));
        assert!(named.iter().any(|test| test == failed), "{name}: {named:?}");
        assert_eq!(named.len(), *count, "{name}: {named:?}");

        let pattern = narrowed_selector(name, command, failed, selector);
        assert!(pattern.is_match(failed), "{name}: {pattern} misses its own");
        for sibling in ["plain words pass", &format!("{failed} suffix")] {
            assert!(
                !pattern.is_match(sibling),
                "{name}: {pattern} takes {sibling}"
            );
        }
    }
    assert_eq!(
        adapter("unittest").failed_tests(&recorded("unittest", "failed/pattern").output()),
        None,
        "unittest cannot select a method name holding spaces"
    );
    assert_ambiguous_bun_title_selects_the_failed_test();
}

/// bun prints the tests `outer > item` and `outer` / `item` alike, so the pattern takes both.
fn assert_ambiguous_bun_title_selects_the_failed_test() {
    let bun = adapter("bun-test");
    assert_eq!(
        bun.failed_tests(&recorded("bun-test", "failed/ambiguous").output()),
        Some(vec!["outer > item".to_string()])
    );
    let pattern = narrowed_selector(
        "bun-test",
        "bun test ambiguous.test.js",
        "outer > item",
        &Selector::After("-t"),
    );
    assert!(pattern.is_match("outer > item"), "{pattern}");
    assert!(pattern.is_match("outer item"), "{pattern}");
    assert!(!pattern.is_match("outer items"), "{pattern}");

    let rerun = recorded("bun-test", "failed/selected-ambiguous");
    assert_eq!(
        classify(&bun.parse(&rerun.output()), rerun.exit_code),
        RunOutcome::Failed
    );
}

/// Write `script` as the executable `bin/python3` under `dir`.
fn install_stub(dir: &Path, script: &str) {
    let path = dir.join("bin/python3");
    fs::create_dir_all(dir.join("bin")).expect("create bin");
    fs::write(&path, script).expect("write the stub");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod the stub");
}

/// A stub that logs its command line to `marker` and replays the recorded passing run when
/// asked for the failed test by name, else the recorded failing run.
fn replaying_stub(marker: &Path) -> String {
    let quoted = |path: &Path| shell_word(path.to_str().expect("UTF-8 path")).into_owned();
    format!(
        "#!/bin/sh\n\
         printf '%s\\n' \"$0 $*\" >> {marker}\n\
         case \" $* \" in\n\
         *' {STUB_ID} '*) cat {pass} >&2; exit 0 ;;\n\
         esac\n\
         cat {fail} >&2\n\
         exit 1\n",
        marker = quoted(marker),
        pass = quoted(&fixture_path("unittest", "one-pass.stderr")),
        fail = quoted(&fixture_path("unittest", "one-fail.stderr")),
    )
}

fn run_in(cwd: &Path, command: &str) -> Run {
    let output = Command::new("sh")
        .args(["-c", command])
        .current_dir(cwd)
        .output()
        .expect("run sh");
    Run {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        exit_code: output.status.code(),
    }
}

/// Preconditions: the command holds no shell metacharacter and is one simple command, its
/// located argv equals the raw argv and the adapter recognises it (`sole_runner_invocation`),
/// and it runs in `cwd` itself, so `narrowed_command` adds no `cd`.
#[test]
fn unittest_failed_test_reruns_by_name_through_a_stub() {
    let command = "./bin/python3 -m unittest test_fixture -v";
    let project = TempDir::new().expect("project dir");
    let log = TempDir::new().expect("log dir");
    let cwd = project.path();
    let marker = log.path().join("argv.log");
    install_stub(cwd, &replaying_stub(&marker));

    let sole = sole_runner_invocation(command, cwd).expect("one recognised runner command");
    assert_eq!(sole.adapter.name(), "unittest");
    assert_eq!(sole.argv, words(command));
    assert_eq!(sole.dir, cwd);

    let first = run_in(cwd, command);
    assert_eq!(first.exit_code, Some(1), "stub stderr: {}", first.stderr);
    let failed = sole.adapter.failed_tests(&first.output());
    assert_eq!(failed, Some(vec![STUB_ID.to_string()]));
    let narrowed = narrowed_command(&sole, cwd, &failed.unwrap_or_default())
        .expect("the named failure narrows the command");
    assert_eq!(
        narrowed,
        format!("./bin/python3 -m unittest -v {STUB_ID}"),
        "the module operand goes, the flag stays"
    );

    let second = run_in(cwd, &narrowed);
    assert_eq!(second.exit_code, Some(0), "stub stderr: {}", second.stderr);
    let logged = fs::read_to_string(&marker).expect("read the marker");
    assert_eq!(
        logged.lines().collect::<Vec<_>>(),
        [command, narrowed.as_str()]
    );

    install_stub(cwd, "#!/bin/sh\necho error\nexit 1\n");
    let unreadable = run_in(cwd, command);
    assert_eq!(unreadable.exit_code, Some(1));
    assert_eq!(unreadable.stdout, "error\n");
    assert_eq!(sole.adapter.failed_tests(&unreadable.output()), None);
    assert_eq!(narrowed_command(&sole, cwd, &[]), None);
}

/// The narrowed form of `command`, which must be one command that `runner` recognises.
fn narrowed_by(runner: &str, command: &str, cwd: &Path, failed: &str) -> Option<String> {
    let sole = sole_runner_invocation(command, cwd)
        .unwrap_or_else(|| panic!("{command} is not one recognised runner command"));
    assert_eq!(sole.adapter.name(), runner, "{command}");
    narrowed_command(&sole, cwd, &[failed.to_string()])
}

#[test]
fn scripted_early_stop_commands_are_never_narrowed() {
    let dir = TempDir::new().expect("tempdir");
    #[rustfmt::skip]
    let cases: [(&str, &str, &str, &[&str]); 5] = [
        ("unittest", "python3 -m unittest test_a -v", "test_a.ATests.test_x",
            &["-f", "-vf", "--failfast"]),
        ("mocha", "mocha a.test.js", "suite fails", &["-b", "--bail"]),
        ("rspec", "rspec spec/a_spec.rb", "Widget fails", &["--fail-fast", "--fail-fast=2", "-n"]),
        ("minitest", "ruby -Itest test/a_test.rb", "ATest#test_x", &["--fail-fast"]),
        ("bun-test", "bun test a.test.js", "fails", &["--bail", "--bail=2"]),
    ];
    for (runner, command, failed, stop_flags) in cases {
        let narrowed = narrowed_by(runner, command, dir.path(), failed);
        assert!(narrowed.is_some(), "{command} was not narrowed");
        for flag in stop_flags {
            let stopping = format!("{command} {flag}");
            assert_eq!(
                narrowed_by(runner, &stopping, dir.path(), failed),
                None,
                "{stopping} may have ended before every test ran"
            );
        }
    }
}
