//! Frozen contract for `loom stats export --out <file>`, driven through the built binary:
//! the command writes a file that holds no free-form text of the archived record, says how
//! many plans it wrote and that loom sends nothing, refuses to replace the file on a second
//! run, and requires `--out` (a usage error, exit code 2).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{json, Value};
use tempfile::TempDir;

const PLAN_ID: &str = "SENTINEL-plan-1";
const EXPORT_FILE: &str = "export.json";

/// One temp root holding the four directories the command runs against.
struct Sandbox {
    root: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        let sandbox = Self {
            root: TempDir::new().expect("cannot create the temp root"),
        };
        for name in ["home", "loom-home", "cwd", "out"] {
            fs::create_dir_all(sandbox.dir(name)).expect("cannot create a sandbox directory");
        }
        fs::write(
            sandbox.dir("loom-home").join("config.toml"),
            "[update]\ncheck = false\n",
        )
        .expect("cannot write the loom config");
        seed_record(&sandbox.dir("loom-home"));
        sandbox
    }

    fn dir(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn export_path(&self) -> PathBuf {
        self.dir("out").join(EXPORT_FILE)
    }
}

fn tokens() -> Value {
    json!({ "input": 1000, "cache_write": 200, "cache_read": 3000, "output": 400 })
}

fn stage_json() -> Value {
    json!({
        "id": "SENTINEL-stage-1",
        "name": "SENTINEL-stage-name",
        "stage_type": "standard",
        "status": "completed",
        "started_at": "2026-12-20T10:00:00Z",
        "completed_at": "2026-12-20T10:50:00Z",
        "execution_secs": 3000,
        "model": "SENTINEL-model",
        "effort": "SENTINEL-effort",
        "phases": [],
        "tokens": tokens(),
        "review_rounds": 2
    })
}

fn model_json() -> Value {
    json!({
        "model": "SENTINEL-model",
        "effort": "SENTINEL-effort",
        "lane": "claude",
        "agents": 1,
        "tokens": tokens()
    })
}

/// A version 2 plan record in which every free-form string carries `SENTINEL`.
fn plan_record() -> Value {
    json!({
        "schema_version": 2,
        "plan_id": PLAN_ID,
        "plan_name": "SENTINEL-plan-name",
        "project": "SENTINEL-project",
        "started_at": "2026-12-20T10:00:00Z",
        "ended_at": "2026-12-20T11:00:00Z",
        "wall_secs": 3600,
        "execution_secs": 3000,
        "totals": tokens(),
        "stages": [stage_json()],
        "models": [model_json()],
        "languages": ["SENTINEL-private-language", "rust"]
    })
}

fn seed_record(loom_home: &Path) {
    let plans = loom_home.join("stats").join("plans");
    fs::create_dir_all(&plans).expect("cannot create the stats plans directory");
    let text = serde_json::to_string_pretty(&plan_record()).expect("cannot encode the record");
    fs::write(plans.join(format!("{PLAN_ID}.json")), text).expect("cannot write the plan record");
}

fn run_export(sandbox: &Sandbox, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_loom"))
        .args(["stats", "export"])
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", sandbox.dir("home"))
        .env("LOOM_HOME", sandbox.dir("loom-home"))
        .env("TMPDIR", sandbox.root.path())
        .current_dir(sandbox.dir("cwd"))
        .stdin(Stdio::null())
        .output()
        .expect("cannot run the loom binary")
}

fn export_to(sandbox: &Sandbox, file: &Path) -> Output {
    let arg = file.to_string_lossy().into_owned();
    run_export(sandbox, &["--out", arg.as_str()])
}

fn describe(output: &Output) -> String {
    format!(
        "exit: {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_languages(value: &Value, report: &str) {
    let names: Vec<&str> = value
        .as_array()
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    assert_eq!(
        names.len(),
        2,
        "languages must hold exactly two entries, got {names:?}\n{report}"
    );
    assert!(
        names.contains(&"other") && names.contains(&"rust"),
        "languages must hold other and rust, got {names:?}\n{report}"
    );
}

fn assert_archive_shape(archive: &Value, report: &str) {
    assert_eq!(archive["format_version"], 1, "format_version\n{report}");
    assert_eq!(archive["archive"]["plans"], 1, "archive.plans\n{report}");
    assert_eq!(
        archive["archive"]["skipped"], 0,
        "archive.skipped\n{report}"
    );
    let plan = &archive["plans"][0];
    assert_languages(&plan["languages"], report);
    assert_eq!(
        plan["stages"][0]["review_rounds"], 2,
        "plans[0].stages[0].review_rounds\n{report}"
    );
}

fn assert_first_run_exports(sandbox: &Sandbox) {
    let file = sandbox.export_path();
    let output = export_to(sandbox, &file);
    let report = describe(&output);
    assert!(
        output.status.success(),
        "the first export must succeed\n{report}"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Wrote 1 plan"),
        "stdout must report the one plan\n{report}"
    );
    assert!(
        stdout.contains("loom sends nothing"),
        "stdout must state that loom sends nothing\n{report}"
    );
    let text = fs::read_to_string(&file)
        .unwrap_or_else(|err| panic!("the export file is missing: {err}\n{report}"));
    assert!(
        !text.contains("SENTINEL"),
        "the archive leaks free-form text from the record\n{report}"
    );
    let archive: Value = serde_json::from_str(&text)
        .unwrap_or_else(|err| panic!("the archive is not JSON: {err}\n{report}"));
    assert_archive_shape(&archive, &report);
}

fn assert_rerun_refused(sandbox: &Sandbox) {
    let file = sandbox.export_path();
    let before =
        fs::read(&file).unwrap_or_else(|err| panic!("cannot read the first export: {err}"));
    let output = export_to(sandbox, &file);
    let report = describe(&output);
    assert!(
        !output.status.success(),
        "a second export to the same path must fail\n{report}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("already exists"),
        "stderr must say the file already exists\n{report}"
    );
    let after = fs::read(&file)
        .unwrap_or_else(|err| panic!("cannot read the export after the refusal: {err}"));
    assert!(
        before == after,
        "the refused export changed the existing file\n{report}"
    );
}

fn assert_out_is_required(sandbox: &Sandbox) {
    let output = run_export(sandbox, &[]);
    let report = describe(&output);
    assert_eq!(
        output.status.code(),
        Some(2),
        "a missing --out is a clap usage error\n{report}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--out"),
        "stderr must name the --out flag\n{report}"
    );
}

#[test]
fn stats_export_command_wired() {
    let sandbox = Sandbox::new();
    assert_first_run_exports(&sandbox);
    assert_rerun_refused(&sandbox);
    assert_out_is_required(&sandbox);
}
