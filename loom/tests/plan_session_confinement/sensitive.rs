//! The project's sensitive files under the real OS sandbox: Bash cannot open one.
//!
//! The probes run under the authoring settings, rebuilt after the files are written. One of
//! the paths holds a `[`, which the settings spell as a glob.

use std::fs;

use std::path::Path;

use loom::plan_session::kind::SessionKind;
use loom::plan_session::sandbox::{write_session_sandbox, SandboxInputs};
use serde_json::Value;
use serial_test::serial;

use super::fixture::{Fixture, LOOM, SECRET};
use super::srt::{quote, Confined};
use super::{assert_ok, assert_unreadable, confined};

/// Project files whose content Bash must not reach.
const CLOSED: [&str; 3] = [".env", "doc/notes/.env.local", "doc/app/[slug]/.env"];

fn write_files(fx: &Fixture) {
    for name in CLOSED.into_iter().chain([".env.example"]) {
        let file = fx.root.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, format!("{SECRET}\n")).unwrap();
    }
}

/// The authoring settings of the fixture as a session launched now gets them.
fn settings_now(fx: &Fixture) -> Value {
    let kind = SessionKind::Authoring;
    let inputs = SandboxInputs {
        project_root: &fx.root,
        runtime: &fx.runtime,
        session_dir: &fx.session,
        kind: &kind,
        loom_bin: Path::new(LOOM),
        home: &fx.home,
        sandbox: true,
    };
    let files = write_session_sandbox(&inputs, &[]).expect("write the session sandbox");
    serde_json::from_str(&fs::read_to_string(files.settings).unwrap()).unwrap()
}

fn deny_read(settings: &Value) -> Vec<&str> {
    let list = settings["sandbox"]["filesystem"]["denyRead"].as_array();
    list.unwrap().iter().filter_map(Value::as_str).collect()
}

#[test]
#[serial]
fn cat_of_a_project_env_file_fails() {
    let Some((mut fx, _)) = confined("cat_of_a_project_env_file_fails") else {
        return;
    };
    write_files(&fx);
    fx.settings = settings_now(&fx);
    assert!(
        deny_read(&fx.settings)
            .iter()
            .any(|entry| entry.ends_with("/.env")),
        "{}",
        fx.settings
    );
    let confined = Confined::new(&fx);
    for name in CLOSED {
        assert_unreadable(&confined, &fx.root.join(name));
    }
    let template = fx.root.join(".env.example");
    let probe = confined.run(&format!("cat {}", quote(&template)), &[]);
    assert_ok(&probe, "a read of the committed template");
    let kept = fs::read_to_string(fx.root.join(".env")).unwrap();
    assert_eq!(kept, format!("{SECRET}\n"), "the host file is untouched");
}
