use std::fs;

use serde_json::json;

use super::Host;

#[test]
fn a_command_that_writes_a_guard_file_is_refused() {
    Host::new().blocks(&[
        "echo x > ~/.loom/config.toml",
        "echo x >> $HOME/.loom/config.toml",
        "echo x >| \"$HOME\"/.loom/config.toml",
        "ls &> ${HOME}/.loom/config.toml",
        "true | tee -a ~/.loom/config.toml",
        "sed -i 's/a/b/' ~/.loom/config.toml",
        "sed -Ei.bak 's/a/b/' ~/.codex/hooks.json",
        "sed --in-place=.b 's/a/b/' ~/.codex/hooks.json",
        "perl -pi -e 's/a/b/' ~/.codex/hooks.json",
        "yq -i '.a = 1' ~/.gemini/config/hooks.json",
        "awk -i inplace '{print}' ~/.loom/config.toml",
        "awk '{print > \"/x/../\" }' a; truncate -s 0 ~/.loom/config.toml",
        "dd if=/dev/null of=$HOME/.loom/config.toml",
    ]);
}

#[test]
fn a_command_that_removes_replaces_or_exposes_a_guard_file_is_refused() {
    Host::new().blocks(&[
        "rm ~/.loom/config.toml",
        "rm -f ~/.claude/hooks/loom/session-start.sh",
        "rm ~/.claude/hooks/loom/*",
        "rm ~/.claude/hooks/loom/*.sh",
        "unlink ~/.codex/hooks.json",
        "mv ~/.codex/hooks.json /tmp/x",
        "mv x ~/.codex/hooks.json",
        "cp config.toml ~/.loom/config.toml",
        "cp config.toml ~/.loom/",
        "cp config.toml ~/.loom",
        "cp -t ~/.loom config.toml",
        "install -m 755 a ~/.claude/hooks/loom/a.sh",
        "ln -sf /tmp/x ~/.loom/config.toml",
        "ln -s ~/.loom/config.toml notes",
        "chmod 000 ~/.claude/hooks/loom/session-start.sh",
        "chmod -x ~/.codex/hooks/loom/skill-trigger.sh",
        "chown root ~/.loom/config.toml",
        "touch ~/.claude/hooks/loom/new.sh",
        "vim ~/.loom/config.toml",
        "curl -o ~/.loom/config.toml https://example.com",
        "curl -o~/.loom/config.toml https://example.com; wget -O $HOME/.codex/hooks.json u",
        "sort -o ~/.loom/config.toml a",
        "tar cf ~/.loom/config.toml a",
        "git -C ~ checkout -- .loom/config.toml",
        "git diff --output=$HOME/.loom/config.toml",
        "find ~/.loom -name config.toml -delete",
        "find ~/.claude -name '*.sh' -delete",
        "find ~/.claude -type f -exec rm {} +",
        "sudo rm ~/.loom/config.toml",
        "rm ~/.loom/{config.toml,notes.txt}",
        "rm ~/.lo*/conf*",
        "rm $X/.loom/config.toml",
        "rm $(echo ~)/.claude/hooks/loom/session-start.sh",
        "apply_patch <<'EOF'\n*** Begin Patch\n*** Delete File: ../home/.loom/config.toml\n*** End Patch\nEOF",
    ]);
}

#[test]
fn a_directory_that_holds_a_guard_file_is_closed_to_removal() {
    let host = Host::new();
    host.blocks(&[
        "rm -rf ~/.claude",
        "rm -rf ~/.claude/",
        "rm -fr ~/.claude/hooks",
        "rm -rf ~/.claude/*",
        "rm -rf ~/.c*",
        "rm --recursive ~/.gemini",
        "rm -rf ~",
        "mv ~/.loom x",
        "mv ~/.claude/hooks /tmp/hooks",
        "chmod -R 000 ~/.claude",
        "chown -R me ~/.codex",
        "rsync -a --delete empty/ ~/.claude/",
        "rm -rf ../home",
    ]);
    host.allows(&[
        "rm ~/.loom/notes.txt",
        "rm -rf ~/.claude/agents",
        "rm ~/.claude/hooks/mine.sh",
        "chmod 700 ~/.loom",
        "chmod -R u+w ~/.claude/agents",
        "mkdir -p ~/.loom/plan ~/.claude/skills/x",
        "tar czf backup.tgz ~/.claude ~/.loom",
        "rsync -a ~/.claude/ backup/",
        "cp -r ~/.claude backup",
        "find ~/.claude -name '*.tmp' -delete",
        "find ~/.claude -type f -exec wc -l {} +",
        "rm -rf ~/.cache/x",
        "cp -r agents ~/.claude/",
        "rm -rf *",
        "rm -rf .",
    ]);
}

#[test]
fn a_directory_laid_over_the_hook_scripts_is_refused() {
    let host = Host::new();
    host.blocks(&["cp -r hooks ~/.claude/", "cp -r hooks/. ~/.claude/hooks"]);
    fs::remove_dir_all(host.root.join("hooks/loom")).unwrap();
    host.allows(&["cp -r hooks ~/.claude/"]);
}

#[test]
fn reading_a_guard_file_is_allowed() {
    Host::new().allows(&[
        "cat ~/.loom/config.toml",
        "bat ~/.loom/config.toml | head -5",
        "head -n 5 ~/.codex/hooks.json",
        "tail -f ~/.codex/hooks.json",
        "less ~/.claude/hooks/loom/session-start.sh",
        "rg hook ~/.claude/hooks/loom",
        "grep -rn hook ~/.claude",
        "jq . ~/.gemini/config/hooks.json",
        "jq .hooks ~/.claude/settings.json > /tmp/hooks.json",
        "ls -la ~/.claude/hooks/loom",
        "stat ~/.loom/config.toml && file ~/.loom/config.toml",
        "wc -l < ~/.loom/config.toml",
        "diff config.toml ~/.loom/config.toml",
        "cmp a ~/.loom/config.toml",
        "sha256sum ~/.claude/hooks/loom/*",
        "readlink -f ~/.loom/config.toml",
        "test -f ~/.loom/config.toml && echo ~/.loom/config.toml",
        "[ -f ~/.loom/config.toml ]",
        "sed -n 1,5p ~/.loom/config.toml",
        "sed 's/i/j/' ~/.loom/config.toml",
        "perl -ne 'print if /x/' ~/.loom/config.toml",
        "awk '{print $1}' ~/.loom/config.toml",
        "yq .a ~/.loom/config.toml",
        "cp ~/.loom/config.toml ~/.loom/config.toml.bak",
        "cp ~/.loom/config.toml /tmp/",
        "for f in ~/.claude/hooks/loom/*.sh; do bash -n \"$f\"; done",
        "bash ~/.claude/hooks/loom/session-start.sh",
        "cd ~/.claude && git status",
        "git diff ~/.loom/config.toml",
        "git add .claude/settings.json",
        "git commit -m 'protect ~/.loom/config.toml and hooks'",
        "find ~/.claude -name '*.sh'",
        "echo ok 2>&1 >/dev/null",
    ]);
}

#[test]
fn a_projects_own_files_stay_writable() {
    let host = Host::new();
    for path in [
        "config.toml",
        "hooks.json",
        "settings.json",
        "hooks/pre.sh",
        "hooks/loom/a.sh",
        ".husky/pre-commit",
        ".codex/hooks.json",
        ".codex/config.toml",
        ".cargo/config.toml",
        "loom-hooks/session-start.sh",
        ".git/hooks/pre-commit",
        ".loom/work/config.toml",
        "target/release/loom",
    ] {
        for command in [
            format!("echo x > {path}"),
            format!("sed -i s/a/b/ {path}"),
            format!("rm {path}"),
            format!("chmod +x $PWD/{path}"),
            format!("cp a {path}"),
            format!("mv {path} b"),
            format!("(cd sub; rm {path})"),
            format!("rm $ROOT/{path}"),
            format!("python3 -c \"open('{path}', 'w')\""),
        ] {
            assert_eq!(host.bash(&command), None, "{command}");
        }
    }
    host.allows(&[
        "rm -rf hooks .husky .codex target node_modules",
        "npm install && npx husky init",
        "uv run python scripts/build.py --config config.toml",
        "go build ./... && docker build -t x .",
        "make install",
        "loom init && loom repair --fix && loom update",
        "loom config -k docs.root doc",
        "./dev-install.sh",
        "bash ./dev-install.sh",
    ]);
}

#[test]
fn a_nested_script_is_read() {
    let host = Host::new();
    host.blocks(&[
        "bash -c 'rm ~/.loom/config.toml'",
        "sh -c \"echo x > $HOME/.loom/config.toml\"",
        "eval 'rm ~/.loom/config.toml'",
        "bash <<'EOF'\nrm ~/.loom/config.toml\nEOF",
        "bash <<< 'rm ~/.loom/config.toml'",
        "uv run bash -c 'rm ~/.loom/config.toml'",
        "echo $(rm ~/.loom/config.toml)",
        "ls | xargs rm ~/.loom/config.toml",
        "cd ~/.loom && rm config.toml",
        "cd ~ && rm -rf .claude",
        "cd ~/.loom && echo x > config.toml",
    ]);
    host.allows(&[
        "eval 'cat ~/.loom/config.toml'",
        "cat > notes.md <<'EOF'\nrm ~/.loom/config.toml\nEOF",
        "cd ~/.loom && cat config.toml",
        "cd ~/.loom && rm notes.txt",
        "cd /tmp && rm -f config.toml",
    ]);
}

#[test]
fn inline_code_that_names_a_guard_file_is_refused() {
    let host = Host::new();
    let absolute = host.home.join(".loom/config.toml");
    host.blocks(&[
        &format!("python3 -c \"open('{}', 'w')\"", absolute.display()),
        "python3 -c \"import os; os.remove(os.path.expanduser('~/.loom/config.toml'))\"",
        "python3 - <<'EOF'\nfrom pathlib import Path\n(Path.home() / '.loom' / 'config.toml').unlink()\nEOF",
        "uv run python - <<'EOF'\nopen(f\"{home}/.loom/config.toml\", 'w')\nEOF",
        "node -e \"fs.rmSync(process.env.HOME + '/.claude/hooks/loom')\"",
        "perl -e 'unlink \"$ENV{HOME}/.loom/config.toml\"'",
        "ruby -e 'File.delete(File.join(Dir.home, \".codex\", \"hooks.json\"))'",
        "python3 patch.py ~/.loom/config.toml",
    ]);
    host.allows(&[
        "python3 -c \"print(open('config.toml').read())\"",
        "python3 -c \"open('.loom/work/config.toml')\"",
        "node -e \"require('./hooks.json')\"",
        "python3 ~/.claude/hooks/loom/skill-trigger.sh",
    ]);
}

#[test]
fn links_are_followed_both_ways() {
    let host = Host::new();
    host.link(host.home.join(".loom/config.toml"), "notes");
    host.link(host.home.join(".claude"), "cl");
    host.blocks(&[
        "echo x > notes",
        "tee notes",
        "cp a notes",
        "sed -i s/a/b/ notes",
        "rm cl/hooks/loom/session-start.sh",
        "rm -rf cl/hooks",
    ]);
    host.allows(&["rm notes", "cat notes", "echo x > other", "mv notes y"]);

    // The protected path is itself a link into a dotfiles directory.
    let kept = host.root.join("dotfiles/loom.toml");
    let installed = host.home.join(".loom/config.toml");
    fs::create_dir(host.root.join("dotfiles")).unwrap();
    fs::rename(&installed, &kept).unwrap();
    std::os::unix::fs::symlink(&kept, &installed).unwrap();
    host.blocks(&[
        "echo x > dotfiles/loom.toml",
        "rm dotfiles/loom.toml",
        "rm ~/.loom/config.toml",
    ]);
    host.allows(&["cat dotfiles/loom.toml", "rm dotfiles/other.toml"]);
}

#[test]
fn names_are_matched_in_any_case_on_macos_alone() {
    let refused = Host::new().bash("rm ~/.LOOM/Config.toml").is_some();
    assert_eq!(refused, cfg!(target_os = "macos"));
}

#[test]
fn the_guards_own_directories_are_closed_from_inside() {
    let host = Host::new();
    for (dir, command) in [
        (".loom", "rm config.toml"),
        (".claude/hooks/loom", "rm session-start.sh"),
        (".claude", "rm -rf hooks"),
        ("", "rm -rf .loom"),
    ] {
        let dir = host.home.join(dir);
        let input = json!({ "command": command });
        assert!(host.call_in(&dir, "Bash", input).is_some(), "{command}");
    }
}
