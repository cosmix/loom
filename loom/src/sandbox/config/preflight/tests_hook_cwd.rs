//! The working-directory rule: which programs it covers, which `cd` moves the
//! directory and which separators carry it.

use super::*;

const RULE: &str = "reads what it runs from";

/// `scene` with every cwd-directed program on its PATH.
fn scene_with_resolvers() -> Scene {
    let scene = scene();
    for name in [
        "npx", "bunx", "bun", "npm", "pnpm", "yarn", "uv", "uvx", "poetry", "tox", "nox", "make",
        "just", "cargo", "go", "gradle", "mvn", "rake", "dotnet", "python3",
    ] {
        executable(&scene.bin.join(name));
    }
    scene
}

fn operator_findings(scene: &Scene, command: &str) -> HookFindings {
    scan_in_stage_worktree(scene, &[operator_document("Stop", command)])
}

fn refused_by_the_rule(scene: &Scene, command: &str) -> bool {
    operator_findings(scene, command)
        .refusals
        .iter()
        .any(|r| r.contains(RULE))
}

#[track_caller]
fn assert_names_files(cases: &[(&str, &[&str])]) {
    let scene = scene_with_resolvers();
    for (program, files) in cases {
        let findings = operator_findings(&scene, &format!("{program} hook"));
        let reason = findings.refusals.iter().find(|r| r.contains(RULE));
        let reason = reason.unwrap_or_else(|| panic!("{program}: {findings:?}"));
        assert!(reason.contains(&format!("`{program}`")), "{reason}");
        for file in *files {
            assert!(reason.contains(file), "{program}: {reason}");
        }
    }
}

#[test]
fn node_resolvers_name_the_files_they_read() {
    assert_names_files(&[
        ("npx", &["node_modules/.bin", ".npmrc"]),
        ("bunx", &["node_modules/.bin", ".npmrc"]),
        ("bun", &["package.json", "bunfig.toml"]),
        ("npm", &["package.json", ".npmrc"]),
        ("pnpm", &["package.json", ".npmrc"]),
        ("yarn", &["package.json", ".npmrc"]),
    ]);
}

#[test]
fn python_and_rust_resolvers_name_the_files_they_read() {
    assert_names_files(&[
        ("uv", &["uv.toml", "pyproject.toml", ".python-version"]),
        ("uvx", &["uv.toml", "pyproject.toml", ".python-version"]),
        ("poetry", &["pyproject.toml"]),
        ("tox", &["tox.ini"]),
        ("nox", &["noxfile.py"]),
        ("cargo", &["rust-toolchain.toml", ".cargo/config.toml"]),
    ]);
}

#[test]
fn make_go_jvm_ruby_and_dotnet_runners_name_the_files_they_read() {
    assert_names_files(&[
        ("make", &["Makefile"]),
        ("just", &["justfile"]),
        ("go", &["go.mod", "go.work"]),
        ("gradle", &["settings.gradle"]),
        ("mvn", &[".mvn/"]),
        ("rake", &["Rakefile"]),
        ("dotnet", &["global.json", "*.csproj"]),
    ]);
}

/// Each `{cd}` is a command list ending in the separator before the program.
#[track_caller]
fn assert_cwd(scene: &Scene, refused: bool, prefixes: &[&str]) {
    for prefix in prefixes {
        for program in ["npx tool", "cargo run"] {
            let command = format!("{prefix} {program}");
            assert_eq!(
                refused_by_the_rule(scene, &command),
                refused,
                "{command}: {:?}",
                operator_findings(scene, &command)
            );
        }
    }
}

#[test]
fn a_literal_cd_outside_every_writable_root_moves_the_directory() {
    let scene = scene_with_resolvers();
    let outside = format!("cd {} &&", scene.outside.display());
    assert_cwd(
        &scene,
        false,
        &[
            &outside,
            "cd /opt/tools &&",
            "cd ~ &&",
            "cd ~/tools &&",
            "cd $HOME &&",
            "cd \"${HOME}/tools\" &&",
            "cd /opt/tools && cd sub &&",
            "cd /opt/tools && cd '$sub' &&",
        ],
    );
}

#[test]
fn a_cd_that_is_relative_dynamic_or_into_a_writable_root_is_refused() {
    let scene = scene_with_resolvers();
    let link = scene.outside.join("link");
    symlink(&scene.writable, &link).unwrap();
    let writable = format!("cd {} &&", scene.writable.display());
    let linked = format!("cd {} &&", link.display());
    assert_cwd(
        &scene,
        true,
        &[
            &writable,
            &linked,
            "cd sub &&",
            "cd ~/repo &&",
            "cd $CLAUDE_PROJECT_DIR &&",
            "cd &&",
            "cd - &&",
            "cd /opt/tools && cd - &&",
            "cd -P /opt/tools &&",
            "cd $DIR &&",
            "cd $(pwd) &&",
            "cd /opt/a /opt/b &&",
            "cd /opt/t* &&",
            "cd /opt/tools && cd ~- &&",
            "cd /opt/tools && cd ~+ &&",
        ],
    );
}

#[test]
fn a_sequence_carries_the_directory_and_other_separators_reset_it() {
    let scene = scene_with_resolvers();
    assert_cwd(
        &scene,
        false,
        &[
            "cd /opt/tools;",
            "cd /opt/tools\n",
            "cd /opt/tools && /bin/true &&",
            "test -d /opt/tools && cd /opt/tools &&",
            "/bin/true; cd /opt/tools &&",
        ],
    );
    assert_cwd(
        &scene,
        true,
        &[
            "cd /opt/tools ||",
            "cd /opt/tools |",
            "cd /opt/tools &",
            "cd /opt/tools && /bin/true ||",
        ],
    );
}

#[test]
fn a_cd_that_may_not_run_or_runs_in_a_subshell_moves_nothing() {
    let scene = scene_with_resolvers();
    assert_cwd(
        &scene,
        true,
        &[
            "true || cd /opt/tools;",
            "true || cd /opt/tools &&",
            "true ||\ncd /opt/tools;",
            "true | cd /opt/tools;",
            "true | cd /opt/tools &&",
            "false && cd /opt/tools;",
            "false && cd /opt/tools\n",
            "if false; then true; cd /opt/tools; fi;",
            "while false; do true; cd /opt/tools; done;",
            "f() { true; cd /opt/tools; };",
        ],
    );
}

#[test]
fn another_way_of_changing_directory_discards_a_fixed_one() {
    let scene = scene_with_resolvers();
    assert_cwd(
        &scene,
        true,
        &[
            "cd /opt/tools && pushd sub &&",
            "cd /opt/tools; popd;",
            "cd /opt/tools; eval 'cd sub';",
            "cd /opt/tools; source env.sh;",
            "cd /opt/tools; . env.sh;",
            "cd /opt/tools; command cd sub;",
            "cd /opt/tools; builtin cd sub;",
        ],
    );
}

#[test]
fn the_writable_root_hit_stays_beside_the_directory_refusal() {
    let scene = scene_with_resolvers();
    let script = scene.writable.join("hook.sh");
    executable(&script);
    let command = format!("cd /somewhere && {}", script.display());
    let refusals = operator_findings(&scene, &command).refusals;
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    assert!(
        refusals[0].contains("session-writable root"),
        "{refusals:?}"
    );

    let command = format!("uvx tool; make; {}", script.display());
    let refusals = operator_findings(&scene, &command).refusals;
    for part in ["`uvx`", "`make`", "hook.sh"] {
        assert!(refusals.iter().any(|r| r.contains(part)), "{refusals:?}");
    }
}

#[test]
fn a_hook_that_reads_nothing_from_its_directory_only_warns() {
    let scene = scene_with_resolvers();
    for command in ["python3 -c pass", "cd /x && true"] {
        let findings = operator_findings(&scene, command);
        assert!(findings.refusals.is_empty(), "{command}: {findings:?}");
        assert_eq!(findings.warnings.len(), 1, "{command}: {findings:?}");
    }
}

#[track_caller]
fn assert_rule(scene: &Scene, commands: &[&str]) {
    for command in commands {
        assert!(
            refused_by_the_rule(scene, command),
            "{command}: {:?}",
            operator_findings(scene, command)
        );
    }
}

#[track_caller]
fn assert_writable_hit(scene: &Scene, commands: &[String]) {
    for command in commands {
        let findings = operator_findings(scene, command);
        assert!(
            findings
                .refusals
                .iter()
                .any(|r| r.contains("resolves to") || r.contains("under the session-writable root")),
            "{command}: {findings:?}"
        );
    }
}

#[track_caller]
fn assert_not_refused(scene: &Scene, commands: &[String]) {
    for command in commands {
        let refusals = operator_findings(scene, command).refusals;
        assert!(refusals.is_empty(), "{command}: {refusals:?}");
    }
}

#[test]
fn a_program_name_in_another_case_is_the_same_program() {
    let scene = scene_with_resolvers();
    executable(&scene.bin.join("NPX"));
    assert_rule(
        &scene,
        &[
            "NPX tool",
            "Env NPX tool",
            "TIMEOUT 5 npx tool",
            "BASH -c 'npx tool'",
        ],
    );
}

#[test]
fn a_cased_spelling_of_a_builtin_is_still_followed_on_path() {
    let scene = scene_with_resolvers();
    executable(&scene.writable.join("Read"));
    symlink(scene.writable.join("Read"), scene.bin.join("Read")).unwrap();
    assert_writable_hit(&scene, &["Read x".to_string()]);
}

#[test]
fn what_a_stateful_builtin_keeps_is_checked() {
    let scene = scene_with_resolvers();
    let writable = scene.writable.display();
    assert_writable_hit(
        &scene,
        &[
            format!("export LD_PRELOAD={writable}/x.so; /usr/bin/true"),
            format!("export PATH={writable}/bin:/usr/bin; tool"),
            format!("declare -x BASH_ENV={writable}/x.sh; /usr/bin/true"),
            format!("trap {writable}/x.sh EXIT"),
            format!("hash -p {writable}/x tool"),
        ],
    );
    assert_not_refused(
        &scene,
        &[
            "cd \"$CLAUDE_PROJECT_DIR\" && /usr/bin/true".to_string(),
            "set -euo pipefail; export LANG=C; /usr/bin/true".to_string(),
        ],
    );
}

#[test]
fn a_relative_word_is_read_from_the_tracked_directory() {
    let scene = scene_with_resolvers();
    executable(&scene.outside.join("run.sh"));
    std::fs::write(scene.repo.join("hook.awk"), "").unwrap();
    let outside = scene.outside.display();
    let parent = scene.repo.parent().unwrap().display();
    let writable = scene.writable.display();
    assert_not_refused(
        &scene,
        &[
            format!("cd {outside} && ./run.sh"),
            format!("cd {outside} && /bin/sh run.sh"),
            format!("cd {outside} && BASH_ENV=./run.sh /usr/bin/true"),
            "cd \"$DIR\" && ./run.sh".to_string(),
        ],
    );
    assert_writable_hit(
        &scene,
        &[
            format!("cd {parent} && /usr/bin/awk -f repo/hook.awk"),
            format!("cd \"$DIR\" && /usr/bin/true ./x {writable}/y"),
            format!("cd \"$DIR\" && A=./x:{writable}/y /usr/bin/true"),
        ],
    );
}

#[test]
fn cd_resolves_dot_dot_as_the_shell_does() {
    let scene = scene_with_resolvers();
    let deep = scene.outside.join("a/b");
    std::fs::create_dir_all(&deep).unwrap();
    symlink(&deep, scene.outside.join("var")).unwrap();
    symlink(&scene.outside, scene.writable.join("out")).unwrap();
    let base = scene.repo.parent().unwrap().display().to_string();
    let outside = scene.outside.display();
    let writable = scene.writable.display();
    let from_root = scene.repo.strip_prefix("/").unwrap().display();
    assert_rule(
        &scene,
        &[
            &format!("cd {outside}/var/../../repo && npx tool"),
            &format!("cd {base}/nonexistent/../repo && npx tool"),
            &format!("cd /opt && cd ../{from_root} && npx tool"),
            &format!("cd {writable}/out && cd .. && npx tool"),
        ],
    );
}

#[test]
fn reserved_words_and_option_clusters_do_not_hide_the_program() {
    let scene = scene_with_resolvers();
    assert_rule(
        &scene,
        &[
            "time npx tool",
            "time -p npx tool",
            "! npx tool",
            "{ npx tool; }",
            "FOO=1 time npx tool",
            "bash -lc 'npx tool'",
        ],
    );
    let writable = scene.writable.display();
    // The code of a clustered `-c` is commands, never a path argument.
    assert_not_refused(&scene, &[format!("/bin/sh -lc 'echo {writable}/x'")]);
    assert_writable_hit(&scene, &["trap cleanup EXIT; ./hook.sh".to_string()]);
}

#[test]
fn control_flow_words_do_not_hide_the_program() {
    let scene = scene_with_resolvers();
    assert_rule(
        &scene,
        &[
            "if true; then npx tool; fi",
            "if npx tool; then true; fi",
            "if ! uvx tool; then true; fi",
            "while npx tool; do true; done",
            "until uvx tool; do true; done",
            "for f in a; do npx tool; done",
            "if false; then true; else uvx tool; fi",
            "if false; then true; elif cargo build; then true; fi",
            "if true\nthen\n  go run .\nfi",
        ],
    );
    assert_cwd(
        &scene,
        true,
        &[
            "if false; then cd /opt/tools; fi;",
            "if cd /opt/tools; then true; fi;",
            "while false; do cd /opt/tools; done;",
        ],
    );
}

#[test]
fn a_login_flag_does_not_hide_the_inline_code() {
    let scene = scene_with_resolvers();
    assert_rule(
        &scene,
        &[
            "bash -l -c 'npx tool'",
            "bash --login -c 'uvx tool'",
            "sh -l -c 'cargo build'",
        ],
    );
}

#[test]
fn a_cd_behind_a_reserved_word_is_not_credited() {
    let scene = scene_with_resolvers();
    assert_cwd(
        &scene,
        true,
        &[
            "! cd /opt/tools &&",
            "time cd /opt/tools;",
            "X=1 time cd /opt/tools;",
            "false && { true; cd /opt/tools; };",
        ],
    );
}

#[test]
fn a_state_change_stops_a_later_cd_being_credited() {
    let scene = scene_with_resolvers();
    let repo = scene.repo.display();
    let home = format!("HOME={repo}; cd ~ &&");
    let exported = format!("export HOME={repo}; cd ~ &&");
    let writable = scene.writable.display();
    let moved_again = format!("cd /opt/tools; export A=1; cd {writable} &&");
    assert_cwd(
        &scene,
        true,
        &[
            &home,
            &exported,
            &moved_again,
            "HOME=\"$PWD\"; cd ~ &&",
            "trap 'x' DEBUG; cd /opt &&",
            "alias cd=true\ncd / &&",
            "CDPATH=\"$PWD\"; cd /opt &&",
            "cd /opt/tools && CDPATH=\"$PWD\" cd sub &&",
            ". env.sh; cd /opt/tools &&",
        ],
    );
}

#[test]
fn state_that_cannot_redirect_cd_keeps_a_later_cd_credited() {
    let scene = scene_with_resolvers();
    let hooks = scene.temp.path().join("tools/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    executable(&hooks.join("lint.sh"));
    assert_cwd(
        &scene,
        false,
        &[
            "set -euo pipefail; cd ~/tools &&",
            "export LANG=C; cd ~/tools &&",
            ". \"$HOME/.nvm/nvm.sh\"; cd ~/tools &&",
            "source ~/.nvm/nvm.sh && cd /opt/tools &&",
            ". \"$NVM_DIR/nvm.sh\"; cd /opt/tools &&",
            "eval \"$(ssh-agent -s)\"; cd /opt/tools &&",
            "read -r line; cd /opt/tools &&",
            "trap 'rm -f \"$tmp\"' EXIT; cd /opt/tools &&",
            "shopt -s nullglob; cd /opt/tools &&",
            "unset FOO; cd /opt/tools &&",
            "export PATH=\"$HOME/bin:$PATH\"; cd /opt/tools &&",
            "printf '%s' \"$x\"; cd /opt/tools &&",
        ],
    );
    let script = "export LANG=C; cd ~/tools/hooks && ./lint.sh".to_string();
    assert_not_refused(&scene, &[script]);
}

#[test]
fn state_that_can_redirect_cd_stops_it_being_credited() {
    let scene = scene_with_resolvers();
    assert_cwd(
        &scene,
        true,
        &[
            "export \"$name\"; cd ~ &&",
            "printf -v HOME %s x; cd ~ &&",
            "read -r HOME; cd ~ &&",
            "unset HOME; cd ~ &&",
            "declare -n ref=HOME; cd ~ &&",
            "CDPATH+=:x; cd /opt &&",
            ": \"${CDPATH:=$PWD}\"; cd /opt &&",
            "builtin alias cd=true; cd /opt &&",
            "command enable -n cd; cd /opt &&",
            "shopt -s cdable_vars; cd /opt &&",
            "set -P; cd /opt &&",
            "set -o physical; cd /opt &&",
            "eval 'alias cd=true'; cd /opt &&",
            ". ./env.sh; cd /opt &&",
            ". \"$CLAUDE_PROJECT_DIR/env.sh\"; cd /opt &&",
            "source \"$PWD/env.sh\"; cd /opt &&",
        ],
    );
}

#[test]
fn a_compound_construct_keeps_the_directory_fixed_before_it() {
    let scene = scene_with_resolvers();
    let accepted = [
        "cd ~/tools && npx tool || { echo failed; exit 2; }",
        "cd /opt/tools && npx tool; if [ $? -ne 0 ]; then exit 2; fi",
        "cd /opt/tools && npx tool; (true)",
        "cd /opt/tools && { npx tool; }",
        "cd /opt/tools; if true; then npx tool; fi",
        "cd /opt/tools; for f in a b; do npx tool; done",
    ];
    assert_not_refused(&scene, &accepted.map(String::from));
    assert_rule(
        &scene,
        &[
            "{ cd /opt/tools; }; npx tool",
            "(cd /opt/tools); npx tool",
            "if true; then cd /opt/tools; fi; npx tool",
        ],
    );
}

#[test]
fn a_construct_that_runs_code_again_does_not_keep_the_directory_across_a_move() {
    let scene = scene_with_resolvers();
    assert_rule(
        &scene,
        &[
            "cd /opt/tools; for f in a b; do npx tool; cd \"$DIR\"; done",
            "cd /opt/tools; while true; do npx tool; cd \"$DIR\"; done",
            "cd /opt/tools; if true; then for f in a; do npx tool; cd sub; done; fi",
            "cd /opt/tools; f() { npx tool; }; cd \"$DIR\"; f",
            "cd /opt/tools; function f { true; npx tool; }; cd \"$DIR\"; f",
        ],
    );
}

#[test]
fn a_relative_program_that_exists_in_the_session_directory_is_refused() {
    let scene = scene_with_resolvers();
    for script in [
        "node_modules/.bin/eslint",
        "scripts/check.sh",
        "scripts/time",
    ] {
        let path = scene.repo.join(script);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        executable(&path);
    }
    assert_writable_hit(
        &scene,
        &[
            "source ~/.nvm/nvm.sh && ./node_modules/.bin/eslint .".to_string(),
            "cd \"$(git rev-parse --show-toplevel)\" && ./scripts/check.sh".to_string(),
            "cd \"$DIR\" && /bin/sh scripts/check.sh".to_string(),
            "cd \"$DIR\" && ./scripts/time".to_string(),
        ],
    );
    assert_not_refused(
        &scene,
        &[
            "cd \"$DIR\" && ./run.sh".to_string(),
            "source ~/.nvm/nvm.sh && ./missing.sh".to_string(),
            "cd \"$DIR\" && ./scripts".to_string(),
        ],
    );
}

#[test]
fn a_bare_value_names_a_directory_only_under_a_path_bearing_name() {
    let scene = scene_with_resolvers();
    for dir in ["test", ".venv"] {
        std::fs::create_dir(scene.repo.join(dir)).unwrap();
    }
    std::fs::write(scene.repo.join("config.txt"), "").unwrap();
    assert_not_refused(
        &scene,
        &[
            "export NODE_ENV=test; /usr/bin/true".to_string(),
            "NODE_ENV=test /usr/bin/true".to_string(),
            "env NODE_ENV=test /usr/bin/true".to_string(),
            "declare -x MODE=test; /usr/bin/true".to_string(),
        ],
    );
    let refused = [
        "PATH=test:/usr/bin",
        "PYTHONPATH=test",
        "GIT_DIR=test",
        "JAVA_HOME=test",
        "PYTHONHOME=test",
        "PERL5LIB=test",
        "ZDOTDIR=test",
        "VIRTUAL=.venv",
        "SETTINGS=config.txt",
    ];
    let commands = refused.map(|set| format!("export {set}; /usr/bin/true"));
    assert_writable_hit(&scene, &commands);
}

#[test]
fn a_computed_value_under_a_literal_name_cannot_redirect_cd() {
    let scene = scene_with_resolvers();
    assert_cwd(
        &scene,
        false,
        &[
            "export STAMP=$(date); cd /opt/tools &&",
            "export \"STAMP=$(date)\"; cd /opt/tools &&",
            "export STAMP=\"$NOW\"; cd /opt/tools &&",
            "readonly DIR_NAME=\"$(dirname /a/b)\"; cd /opt/tools &&",
            "wait \"$pid\"; cd /opt/tools &&",
        ],
    );
    assert_cwd(
        &scene,
        true,
        &[
            "export $(cat vars | xargs); cd /opt/tools &&",
            "export \"$(cat vars)\"; cd /opt/tools &&",
            "read -r \"$into\"; cd /opt/tools &&",
            "wait -p HOME; cd /opt/tools &&",
        ],
    );
}

#[test]
fn a_function_header_is_a_prefix_of_the_command_behind_it() {
    let scene = scene_with_resolvers();
    assert_rule(
        &scene,
        &[
            "function f { npx tool; }",
            "function f { npx tool; }; f",
            "function f\n{ npx tool; }",
            "function f() { npx tool; }",
            "function f () { npx tool; }",
            "f() { npx tool; }",
            "function f { cd /opt/tools && npx tool; }",
            "function f { cd /opt/tools; }; npx tool",
            "cd /opt/tools; function g { npx tool; }; function f { . ./x; }; f; g",
        ],
    );
    let findings = operator_findings(&scene, "function f { /usr/bin/true; }");
    assert!(
        findings.warnings.iter().any(|w| w.contains("`function`")),
        "{findings:?}"
    );
    assert_not_refused(
        &scene,
        &["cd /opt/tools && function f { npx tool; }".to_string()],
    );
}

#[test]
fn a_relative_argument_that_exists_in_the_session_directory_is_refused() {
    let scene = scene_with_resolvers();
    let script = scene.repo.join("scripts/env.sh");
    std::fs::create_dir_all(script.parent().unwrap()).unwrap();
    executable(&script);
    executable(&scene.repo.join("env.sh"));
    assert_writable_hit(
        &scene,
        &[
            // Bash sources a bare name from the current directory when PATH lacks it.
            "source ~/.nvm/nvm.sh && . env.sh".to_string(),
            "source ~/.nvm/nvm.sh && source ./scripts/env.sh".to_string(),
            "cd \"$DIR\" && /usr/bin/true scripts/env.sh".to_string(),
            // A word that cannot be placed comes first and must not hide the hit.
            "cd \"$DIR\" && /usr/bin/true ./missing.sh ./scripts/env.sh".to_string(),
            "cd \"$DIR\" && BASH_ENV=./missing.sh:./scripts/env.sh /usr/bin/true".to_string(),
        ],
    );
    assert_not_refused(
        &scene,
        &[
            "source ~/.nvm/nvm.sh && source ./scripts/missing.sh".to_string(),
            "cd \"$DIR\" && /usr/bin/true ./missing.sh ./scripts".to_string(),
        ],
    );
}
