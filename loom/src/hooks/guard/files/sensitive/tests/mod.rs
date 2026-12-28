use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tempfile::TempDir;

use super::judge::Judge;
use super::message::Hit;
use super::{find, NAME};
use crate::fs::sensitive::SensitiveFiles;
use crate::hooks::guard::context::Context;
use crate::hooks::guard::verdict::Unparsed;

mod agy;
mod bash;
mod bash_programs;
mod clients;
mod extra;
mod files;
mod findings;
mod ordinary;
mod review;

/// A project holding fake sensitive files, beside a home of its own.
struct Project {
    _temp: TempDir,
    root: PathBuf,
    home: PathBuf,
}

fn builtin() -> SensitiveFiles {
    SensitiveFiles::with_allow(&[])
}

impl Project {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        let (root, home) = (base.join("proj"), base.join("home"));
        for dir in ["src", "clean", "venv/.env/bin"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        fs::create_dir_all(home.join(".ssh")).unwrap();
        let project = Project {
            _temp: temp,
            root,
            home,
        };
        for name in [
            ".env",
            ".env.example",
            "server.pem",
            "src/main.rs",
            "config.json",
        ] {
            project.put(name);
        }
        fs::write(project.home.join(".ssh/id_rsa"), "fake\n").unwrap();
        project
    }

    fn put(&self, name: &str) {
        fs::write(self.root.join(name), "KEY=fake\n").unwrap();
    }

    fn call(&self, tool: &str, input: Value) -> Result<Option<Hit>, Unparsed> {
        self.call_with(builtin, tool, input, Some(&self.root))
    }

    fn call_with(
        &self,
        policy: fn() -> SensitiveFiles,
        tool: &str,
        input: Value,
        cwd: Option<&Path>,
    ) -> Result<Option<Hit>, Unparsed> {
        let home = self.home.to_str().unwrap();
        let payload = json!({"tool_name": tool, "tool_input": input, "cwd": cwd});
        let path = std::env::var("PATH").unwrap_or_default();
        let ctx = Context::for_test(&[("HOME", home), ("PATH", &path)], payload);
        find(&ctx, &Judge::new(policy, Some(home.to_owned())))
    }

    fn bash(&self, command: &str) -> Option<Hit> {
        self.call("Bash", json!({ "command": command }))
            .unwrap_or_else(|_| panic!("{command:?} does not parse"))
    }

    #[track_caller]
    fn blocks(&self, commands: &[&str]) {
        for command in commands {
            assert!(self.bash(command).is_some(), "must block: {command}");
        }
    }

    #[track_caller]
    fn allows(&self, commands: &[&str]) {
        for command in commands {
            assert_eq!(self.bash(command), None, "must allow: {command}");
        }
    }
}
