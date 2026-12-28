use std::os::unix::fs::symlink;

use serde_json::json;

use super::{Hit, Project};
use crate::fs::sensitive::SensitiveFiles;

fn file(project: &Project, tool: &str, path: &str) -> Option<Hit> {
    let key = if tool == "NotebookEdit" {
        "notebook_path"
    } else {
        "file_path"
    };
    project.call(tool, json!({ key: path })).unwrap()
}

#[test]
fn reading_and_editing_a_sensitive_file_is_refused() {
    let project = Project::new();
    let absolute = project.root.join(".env").display().to_string();
    for tool in ["Read", "Edit", "MultiEdit", "NotebookEdit"] {
        for path in [
            ".env",
            absolute.as_str(),
            "src/../.env",
            "missing/../.env",
            "./.env",
            "~/.ssh/id_rsa",
            "server.pem",
        ] {
            assert!(file(&project, tool, path).is_some(), "{tool} {path}");
        }
        for path in [
            ".env.example",
            "src/main.rs",
            "venv/.env/bin/activate",
            "venv/.env",
        ] {
            assert_eq!(file(&project, tool, path), None, "{tool} {path}");
        }
    }
}

#[test]
fn a_write_is_refused_only_over_an_existing_file() {
    let project = Project::new();
    symlink(".env.local", project.root.join("dangling.txt")).unwrap();
    symlink(".env", project.root.join("link.txt")).unwrap();
    for path in [".env", "src/../.env", "dangling.txt", "link.txt"] {
        assert!(file(&project, "Write", path).is_some(), "{path}");
    }
    for path in [".env.local", "src/.env", "src/main.rs", ".env.example"] {
        assert_eq!(file(&project, "Write", path), None, "{path}");
    }
}

#[test]
fn a_link_to_a_sensitive_file_is_judged_by_its_target() {
    let project = Project::new();
    symlink(project.root.join(".env"), project.root.join("notes.txt")).unwrap();
    assert!(file(&project, "Read", "notes.txt").is_some());
}

#[test]
fn a_grep_is_judged_by_its_path_and_its_glob() {
    let project = Project::new();
    let grep = |input| project.call("Grep", input).unwrap();
    assert!(grep(json!({"pattern": "KEY", "path": ".env"})).is_some());
    for glob in [
        ".env",
        ".env.*",
        ".env*",
        "**/.env",
        "**/{.env,config.json}",
        "*.{pem,crt}",
        "*.ts .env",
        "*.ts,.env",
    ] {
        assert!(
            grep(json!({"pattern": "KEY", "glob": glob})).is_some(),
            "{glob}"
        );
    }
    for glob in [
        "*.rs",
        "!.env",
        "**/*",
        "*.{ts,tsx}",
        ".env.example",
        ".github/**",
    ] {
        assert_eq!(
            grep(json!({"pattern": "KEY", "glob": glob})),
            None,
            "{glob}"
        );
    }
    assert_eq!(grep(json!({"pattern": ".env"})), None);
    assert_eq!(grep(json!({"pattern": "KEY", "path": "."})), None);
}

#[test]
fn a_patch_may_add_a_sensitive_file_and_change_none() {
    let project = Project::new();
    let patch = |body: &str| {
        let command = format!("*** Begin Patch\n{body}\n*** End Patch");
        project
            .call("apply_patch", json!({ "command": command }))
            .unwrap()
    };
    for body in [
        "*** Update File: .env\n@@\n-A\n+B",
        "*** Delete File: .env",
        "*** Add File: .env\n+A=1",
        "*** Update File: src/main.rs\n*** Move to: .env\n@@",
        "*** Update File: .env\n*** Move to: plain.txt\n@@",
        "*** Update File: src/main.rs\n@@\n+x\n*** Update File: server.pem",
    ] {
        assert!(patch(body).is_some(), "{body}");
    }
    for body in [
        "*** Add File: .env.local\n+A=1",
        "*** Update File: .env.example\n@@\n-A\n+cat .env",
        "*** Update File: .env.example\n*** Move to: src/.env",
    ] {
        assert_eq!(patch(body), None, "{body}");
    }
}

#[test]
fn an_allowed_file_opens_and_a_link_from_it_does_not_widen_the_list() {
    let project = Project::new();
    symlink(project.root.join(".env"), project.root.join("test.pem")).unwrap();
    let policy = || SensitiveFiles::with_allow(&["server.pem", "test.pem"]);
    let read = |path: &str| {
        let input = json!({ "file_path": path });
        project
            .call_with(policy, "Read", input, Some(&project.root))
            .unwrap()
    };
    assert_eq!(read("server.pem"), None);
    assert!(read(".env").is_some());
    assert!(read("test.pem").is_some());
}

#[test]
fn a_tool_that_opens_nothing_is_allowed() {
    let project = Project::new();
    let glob = json!({"pattern": "**/.env"});
    assert_eq!(project.call("Glob", glob).unwrap(), None);
    assert_eq!(project.call("Read", json!({})).unwrap(), None);
}
