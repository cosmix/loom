use super::{Hit, Project};

#[test]
fn the_search_pattern_names_no_file() {
    let project = Project::new();
    project.allows(&[
        "rg '\\.env' src",
        "rg .env src",
        "rg -t rust .env src",
        "rg -n -A 3 .env src",
        "grep -n .env config.json",
        "grep -e .env config.json",
        "ag .env src",
        "sed -n '/.env/p' config.json",
        "sed -e s/.env/x/ config.json",
        "sed -ne .env config.json",
        "awk '/.env/' config.json",
        "awk -F .env '{print $1}' config.json",
        "jq .env config.json",
        "jq -r --arg k .env .env config.json",
        "yq eval .env config.json",
        "rg --files",
        "ls -a | grep .env",
        "git ls-files | rg .env",
    ]);
    project.blocks(&[
        "rg KEY .env",
        "rg -e KEY .env",
        "rg --regexp=KEY .env",
        "grep KEY .env",
        "grep -f .env config.json",
        "grep -f.env config.json",
        "ag KEY .env",
        "sed -n 1,5p .env",
        "sed -i s/a/b/ .env",
        "sed -e s/a/b/ .env",
        "awk -F= '{print $2}' .env",
        "jq . .env",
        "jq --rawfile e .env -n '$e'",
        "rg KEY -g .env",
        "grep -r KEY --include=.env src",
    ]);
}

#[test]
fn a_recursive_search_that_reaches_a_sensitive_file_is_refused() {
    let project = Project::new();
    project.blocks(&[
        "grep -r KEY .",
        "grep -rn KEY",
        "grep -R KEY .",
        "grep --recursive KEY .",
        "cd src && grep -r KEY ..",
        "rg --hidden KEY",
        "rg -. KEY",
        "rg -u KEY .",
        "rg -uu KEY .",
        "rg -uuu KEY .",
        "rg --no-ignore KEY .",
        "rg -uu -g '!.env' KEY .",
        "grep -r --exclude=.env KEY .",
    ]);
}

#[test]
fn a_bounded_or_filtered_recursive_search_is_allowed() {
    Project::new().allows(&[
        "rg KEY",
        "rg KEY .",
        "grep KEY config.json",
        "grep -r KEY src",
        "rg --hidden KEY src",
        "rg --hidden -g '!.env' -g '!*.pem' KEY .",
        "rg --hidden --glob='!{.env,server.pem}' KEY",
        "grep -r --exclude=.env --exclude='*.pem' KEY .",
        "grep -r --exclude '.env*' --exclude '*.pem' KEY .",
        "rg --hidden -g '*.rs' KEY",
        "grep -r --include='*.rs' KEY .",
        "rg --hidden -t rust KEY",
        "ls -a | rg --hidden env",
        "grep -r KEY clean",
    ]);
}

/// `-u` and `--no-ignore` alone leave hidden files unread.
#[test]
fn ripgrep_reads_hidden_files_only_when_told_to() {
    let project = Project::new();
    let found = |command: &str| match project.bash(command) {
        Some(Hit::Search { names, .. }) => names,
        other => panic!("{command}: {other:?}"),
    };
    for command in [
        "rg -u KEY",
        "rg --no-ignore KEY .",
        "rg --no-ignore-vcs KEY",
    ] {
        assert_eq!(found(command), ["server.pem"], "{command}");
    }
    for command in [
        "rg -uu KEY",
        "rg -u -u KEY",
        "rg -u --unrestricted KEY",
        "rg -uuu KEY",
    ] {
        assert_eq!(found(command), [".env", "server.pem"], "{command}");
    }
    // A plain `rg` reads `server.pem` as well, so these add the hidden file only.
    for command in ["rg -. KEY", "rg --hidden KEY"] {
        assert_eq!(found(command), [".env"], "{command}");
    }
    project.allows(&[
        "rg -u -g '!*.pem' KEY",
        "rg --no-ignore -g '!server.pem' KEY",
    ]);
}

#[test]
fn a_refused_search_names_the_files_and_the_exclusions() {
    let project = Project::new();
    let flags = |command: &str| match project.bash(command) {
        Some(Hit::Search { names, flags, .. }) => (names, flags),
        other => panic!("{command}: {other:?}"),
    };
    let (names, rg) = flags("rg -uu KEY");
    assert_eq!(names, [".env", "server.pem"]);
    assert_eq!(rg, "-g '!.env' -g '!server.pem'");
    let (_, grep) = flags("grep -r KEY .");
    assert_eq!(grep, "--exclude='.env' --exclude='server.pem'");
    project.allows(&[
        &format!("rg -uu {rg} KEY"),
        &format!("grep -r {grep} KEY ."),
    ]);
}

#[test]
fn git_is_judged_by_what_it_prints() {
    let project = Project::new();
    project.blocks(&[
        "git show HEAD:.env",
        "git show :.env",
        "git show main:conf/.env.production",
        "git -C sub show HEAD:.env",
        "git diff .env",
        "git diff HEAD~1 -- .env",
        "git blame .env",
        "git cat-file -p HEAD:.env",
        "git log -p -- .env",
        "git grep KEY -- .env",
        "git commit -F .env",
        "git config --file .env -l",
    ]);
    project.allows(&[
        "git show HEAD:.env.example",
        "git show HEAD",
        "git diff",
        "git diff --stat .env",
        "git diff -- . ':!.env'",
        "git log --oneline -- .env",
        "git grep .env",
        "git mv .env.example .env.sample",
        "git stash push .env",
    ]);
}

#[test]
fn only_a_whole_path_literal_counts_in_interpreter_code() {
    let project = Project::new();
    std::fs::create_dir(project.root.join("conf")).unwrap();
    project.put("conf/.env");
    project.blocks(&[
        "python3 -c \"print(open('.env').read())\"",
        "python3.12 -c 'print(open(\".env\").read())'",
        "python - <<'EOF'\nprint(open('conf/.env').read())\nEOF",
        "python3 <<'EOF'\nfrom pathlib import Path\nPath(f\"{d}/.env.local\").read_text()\nEOF",
        "python3 -c \"open('server.pem')\"",
        "node -e \"require('fs').readFileSync('.env')\"",
        "bun -e 'await Bun.file(\".env\").text()'",
        "deno eval 'Deno.readTextFileSync(\".env\")'",
        "ruby -e 'puts File.read(\".env\")'",
        "perl -ne print .env",
        "php -r 'echo file_get_contents(\".env\");'",
        "uv run python -c \"open('.env')\"",
        "uv run python - <<'EOF'\nopen('.env')\nEOF",
        "python3 tool.py .env",
    ]);
    project.allows(&[
        "node -e 'console.log(process.env.PORT)'",
        "node -e \"console.log('process.env')\"",
        "node -p process.env.HOME",
        "python3 -c \"print('a.pem'.endswith('.pem'))\"",
        "python3 -c \"print('copy .env.example to .env')\"",
        "python3 -c \"open('.env.example')\"",
        "python3 tool.py <<'EOF'\nopen('.env')\nEOF",
        "python3 - <<'EOF'\ns = s.replace('import.meta.env', 'process.env')\nEOF",
    ]);
}

#[test]
fn find_counts_only_when_it_runs_a_reader_on_a_sensitive_name() {
    let project = Project::new();
    project.blocks(&[
        "find . -name .env -exec cat {} \\;",
        "find . -name '.env*' -exec cat {} +",
        "find . -name '*.pem' -exec echo {} \\; -exec cat {} \\;",
        "find .env -exec cat {} \\;",
        "find src -exec cat .env \\;",
        "fd -H '^\\.env$' -x cat",
    ]);
    project.allows(&[
        "find . -name .env -exec ls -l {} \\;",
        "find . -name '*.rs' -exec cat {} +",
        "find . -type f -not -name .env -exec cat {} +",
        "fd -e rs -x cat",
    ]);
}
