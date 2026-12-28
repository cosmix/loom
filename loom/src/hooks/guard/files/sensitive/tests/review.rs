//! Regression cases: ordinary commands once refused by mistake, and ordinary
//! commands that once printed a secret.

use std::fs;
use std::os::unix::fs::symlink;
use std::process::Command;

use serde_json::json;

use super::super::names::braces;
use super::{Hit, Project};
use crate::fs::sensitive::SensitiveFiles;

impl Project {
    fn nest(&self, name: &str) {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "KEY=fake\n").unwrap();
    }

    /// A repository ignoring `patterns`.
    fn ignoring(&self, patterns: &str) {
        let status = Command::new("git")
            .args(["init", "-q"])
            .current_dir(&self.root)
            .status()
            .unwrap();
        assert!(status.success());
        fs::write(self.root.join(".gitignore"), patterns).unwrap();
    }

    fn found(&self, command: &str) -> Vec<String> {
        match self.bash(command) {
            Some(Hit::Search { names, .. }) => names,
            other => panic!("{command}: {other:?}"),
        }
    }

    fn grep(&self, input: serde_json::Value) -> Option<Hit> {
        self.call("Grep", input).unwrap()
    }
}

#[test]
fn a_hidden_search_leaves_out_what_git_ignores() {
    let project = Project::new();
    project.ignoring(".env\nserver.pem\n");
    project.allows(&["rg --hidden KEY", "rg -. KEY .", "ag --hidden KEY"]);
    for command in [
        "rg -uu KEY",
        "rg --hidden --no-ignore KEY",
        "rg --hidden --no-ignore-vcs KEY",
        "grep -r KEY .",
    ] {
        assert_eq!(project.found(command), [".env", "server.pem"], "{command}");
    }
    fs::write(project.root.join(".gitignore"), "server.pem\n").unwrap();
    assert_eq!(project.found("rg --hidden KEY"), [".env"]);
}

#[test]
fn git_search_text_names_no_file() {
    Project::new().allows(&[
        "git log -p -S process.env",
        "git log -p -Sprocess.env",
        "git log -p -G process.env",
        "git log -p -Gimport.meta.env",
        "git log -p --grep process.env",
        "git log -p --grep=process.env",
        "git log -p --author build.env --committer=build.env",
        "git log -p --format=%h.env",
        "git show --pretty=%h.env HEAD",
        "git diff -O order.env",
    ]);
    Project::new().blocks(&["git log -p -S KEY -- .env", "git show --pretty HEAD:.env"]);
}

#[test]
fn git_grep_leaves_out_an_excluded_pathspec() {
    let project = Project::new();
    project.allows(&[
        "git grep KEY -- ':!.env'",
        "git grep KEY -- . ':(exclude).env'",
        "git grep KEY -- ':^.env' ':!server.pem'",
        "git grep KEY -- ':(exclude,glob)**/.env'",
        "git diff -- ':(glob,exclude)**/.env'",
    ]);
    project.blocks(&["git grep KEY -- ':!x' .env"]);
}

#[test]
fn a_quoted_name_in_code_counts_when_the_file_exists() {
    let project = Project::new();
    project.allows(&[
        "python3 -c \"print('.env.local' in names)\"",
        "python3 -c \"if '.env.local' not in p: pass\"",
        "node -e \"files.filter(f => f !== 'id_ed25519')\"",
    ]);
    project.blocks(&[
        "python3 -c \"open('.env')\"",
        "python3 -c \"open(f'{d}/.env.local')\"",
        "node -e 'read(`${d}/.env.local`)'",
        "ruby -e 'read(\"#{d}/.env.local\")'",
    ]);
}

#[test]
fn an_env_file_handed_on_by_a_launcher_is_allowed() {
    let project = Project::new();
    project.allows(&[
        "dotenv -e .env npm start",
        "npx dotenv -e .env -- prisma migrate",
        "dotenvx run -f .env -- node server.js",
        "env-cmd -f .env node server.js",
        "kubectl create secret generic s --from-env-file=.env",
        "kubectl create configmap c --from-env-file .env",
        "zip -r out.zip . -x .env server.pem",
        "zip -r out.zip . --exclude .env",
        "tar czf out.tgz --exclude .env src",
    ]);
    project.blocks(&[
        "dotenv -e .env -- cat .env",
        "dotenv -e .env -p KEY",
        "dotenvx get -f .env KEY",
        "kubectl apply -f .env -o yaml",
        "kubectl get -f .env",
        "zip out.zip .env",
        "zip -x skip out.zip -r .env",
        "tar czf out.tgz .env",
    ]);
}

#[test]
fn a_file_handed_to_a_deploy_tool_is_allowed_unless_it_is_printed() {
    let project = Project::new();
    project.put("secrets.yaml");
    project.allows(&[
        "kubectl apply -f secrets.yaml",
        "kubectl -n prod create --filename=secrets.yaml",
        "kubectl replace -f=secrets.yaml",
        "kubectl delete --filename secrets.yaml",
        "helm upgrade app ./chart -f secrets.yaml",
        "helm install app ./chart --values=secrets.yaml",
        "gcloud auth activate-service-account --key-file=server.pem",
        "gcloud auth activate-service-account --key-file server.pem",
        "uvicorn app:app --ssl-keyfile server.pem --ssl-certfile=server.pem",
        "flutter run --dart-define-from-file=.env",
    ]);
    project.blocks(&[
        "kubectl apply -f secrets.yaml -o yaml",
        "kubectl apply -f secrets.yaml -oyaml",
        "kubectl create -f secrets.yaml --output=json",
        "kubectl create -f secrets.yaml --dry-run=client",
        "kubectl replace -f secrets.yaml --dry-run",
        "kubectl apply -f secrets.yaml && cat secrets.yaml",
        "cat --key-file=secrets.yaml secrets.yaml",
    ]);
}

#[test]
fn a_recursive_search_that_prints_no_line_is_allowed() {
    let project = Project::new();
    project.allows(&[
        "grep -rl KEY .",
        "grep -rc KEY .",
        "grep -rq KEY .",
        "grep -rL KEY .",
        "grep -r --files-with-matches KEY .",
        "rg -uu -l KEY",
        "rg --hidden --count KEY",
    ]);
    project.blocks(&["grep -rn KEY .", "rg -uuL KEY"]);
}

#[test]
fn an_allowed_target_is_readable_by_any_name() {
    let project = Project::new();
    project.nest("ci/dev.env");
    fs::remove_file(project.root.join(".env")).unwrap();
    symlink("ci/dev.env", project.root.join(".env")).unwrap();
    let policy = || SensitiveFiles::with_allow(&["ci/dev.env"]);
    for command in ["cat .env", "cat ci/dev.env"] {
        let input = json!({ "command": command });
        let hit = project.call_with(policy, "Bash", input, Some(&project.root));
        assert_eq!(hit.unwrap(), None, "{command}");
    }
    project.blocks(&["cat .env"]);
}

#[test]
fn a_glob_is_judged_by_every_name_it_lists() {
    let project = Project::new();
    project.nest("certs/server.key");
    project.blocks(&[
        "cat certs/*",
        "cat certs/server.*",
        "cat c*/serv*",
        "cat *",
        "head -n 1 certs/s?rver.key",
        "cp certs/* /tmp/x",
    ]);
    project.allows(&[
        "ls *",
        "ls certs/*",
        "rm certs/*",
        "cat src/*",
        "cat c*/*.rs",
        "git add certs/*",
    ]);
    fs::remove_file(project.root.join("server.pem")).unwrap();
    project.allows(&["cat *"]);
}

#[test]
fn a_recursive_search_is_followed_below_its_root() {
    let project = Project::new();
    project.nest("clean/packages/api/.env");
    for command in ["grep -rn KEY clean", "rg -uu KEY clean"] {
        assert_eq!(project.found(command), ["packages/api/.env"], "{command}");
    }
    assert_eq!(
        project.found("rg --hidden KEY clean"),
        ["packages/api/.env"]
    );
    project.allows(&[
        "rg -u KEY clean",
        "rg KEY clean",
        "grep -r --exclude=.env KEY clean",
        "grep -r --exclude-dir=packages KEY clean",
        "grep -r --exclude-dir api KEY clean",
        "grep -r --include='*.rs' KEY clean",
        "rg --hidden -g '!packages/**' KEY clean",
        "rg --hidden -g '!api' KEY clean",
    ]);
}

#[test]
fn a_recursive_search_stops_at_its_depth() {
    let project = Project::new();
    project.nest("clean/a/b/c/d/e/f/g/.env");
    project.allows(&["grep -r KEY clean"]);
}

#[test]
fn excluding_one_directory_leaves_the_root_searched() {
    let project = Project::new();
    project.blocks(&["rg --hidden -g '!.git/**' KEY"]);
}

#[test]
fn a_grep_that_prints_lines_of_a_directory_is_judged_by_its_files() {
    let project = Project::new();
    let content = |extra: serde_json::Value| {
        let mut input = json!({"pattern": "KEY", "output_mode": "content"});
        for (key, value) in extra.as_object().unwrap() {
            input[key] = value.clone();
        }
        project.grep(input)
    };
    assert!(content(json!({})).is_some());
    assert!(content(json!({"path": "."})).is_some());
    for extra in [
        json!({"glob": "!.env*"}),
        json!({"glob": "!.env* !*.pem"}),
        json!({"glob": "!{.env,server.pem}"}),
        json!({"glob": "*.rs"}),
        json!({"type": "rust"}),
        json!({"path": "src"}),
    ] {
        assert_eq!(content(extra.clone()), None, "{extra}");
    }
    for mode in ["files_with_matches", "count"] {
        let input = json!({"pattern": "KEY", "output_mode": mode});
        assert_eq!(project.grep(input), None, "{mode}");
    }
    assert_eq!(project.grep(json!({"pattern": "KEY"})), None);
    project.ignoring(".env\nserver.pem\n");
    assert_eq!(content(json!({})), None);
}

#[test]
fn fd_extensions_are_judged_as_globs() {
    let project = Project::new();
    project.blocks(&[
        "fd -e pem -x cat",
        "fd --extension key -x cat",
        "fd --extension=pem -X cat",
        "fd -epem -x cat",
    ]);
    project.allows(&["fd -e pem -x ls", "fd -e rs -x cat"]);
}

#[test]
fn a_link_to_a_certificate_bundle_is_no_secret() {
    let project = Project::new();
    let outside = project.root.parent().unwrap().join("system");
    fs::create_dir_all(&outside).unwrap();
    for name in ["ca-bundle.crt", "project-env"] {
        fs::write(outside.join(name), "fake\n").unwrap();
    }
    symlink(
        outside.join("ca-bundle.crt"),
        project.root.join("src/ca.pem"),
    )
    .unwrap();
    symlink(outside.join("project-env"), project.root.join("src/.env")).unwrap();
    project.allows(&["cat src/ca.pem"]);
    project.blocks(&["cat src/.env"]);
}

#[test]
fn a_brace_list_past_the_cap_stays_unexpanded() {
    let items: Vec<String> = (0..5_000).map(|n| n.to_string()).collect();
    let word = format!("a{{{}}}", items.join(","));
    assert_eq!(braces(&word), std::slice::from_ref(&word));
    assert_eq!(braces("{a,b}.pem"), ["b.pem", "a.pem"]);
}
