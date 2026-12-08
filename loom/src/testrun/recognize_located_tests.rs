//! [`located_invocations`] pins the directory each argv runs in.

use std::fs;
use std::path::PathBuf;

use super::{invocations, located_invocations};

fn argv(words: &str) -> Vec<String> {
    words.split_whitespace().map(str::to_string).collect()
}

#[test]
fn each_argv_carries_the_directory_it_runs_in() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("web")).unwrap();
    fs::write(
        root.join("web/package.json"),
        r#"{"scripts":{"test":"tsc && cd sub && vitest run"}}"#,
    )
    .unwrap();
    let command = "make && cd web && bun run test src/a && ls";

    let found = located_invocations(command, root);

    let web: PathBuf = root.join("web");
    assert_eq!(
        found,
        vec![
            (root.to_path_buf(), argv("make")),
            (web.clone(), argv("tsc")),
            (web.join("sub"), argv("vitest run src/a")),
            (web, argv("ls")),
        ],
        "a cd inside the package script moves only the script's own commands"
    );
    let argvs: Vec<Vec<String>> = found.into_iter().map(|(_, argv)| argv).collect();
    assert_eq!(invocations(command, root), argvs);
}
