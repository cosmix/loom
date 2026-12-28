//! Launched commands, exclusions after a destination, and walks over links.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::Command;

use serde_json::json;

use super::{Hit, Project};

impl Project {
    /// A fake file outside the project.
    fn outside(&self, name: &str) -> PathBuf {
        let dir = self.root.parent().unwrap().join("outside");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, "KEY=fake\n").unwrap();
        path
    }

    fn repository(&self, ignored: &str) {
        let status = Command::new("git")
            .args(["init", "-q"])
            .current_dir(&self.root)
            .status()
            .unwrap();
        assert!(status.success());
        fs::write(self.root.join(".gitignore"), ignored).unwrap();
    }

    fn remove(&self, name: &str) {
        fs::remove_file(self.root.join(name)).unwrap();
    }

    fn grep_content(&self) -> Option<Hit> {
        let input = json!({"pattern": "KEY", "output_mode": "content"});
        self.call("Grep", input).unwrap()
    }
}

#[test]
fn an_exclusion_after_the_destination_is_no_operand() {
    let project = Project::new();
    project.allows(&[
        "rsync -avz ./ host:/app --exclude .env",
        "rsync -avz ./ host:/app --exclude .env --exclude server.pem",
        "rsync -a src/ /tmp/x --ignore .env",
        "tar czf out.tgz src --exclude .env",
    ]);
    project.blocks(&[
        "rsync -a .env host:/app --exclude x",
        "rsync -a ./ .env --exclude x",
    ]);
}

#[test]
fn a_launched_commands_options_are_not_the_launchers() {
    Project::new().allows(&[
        "dotenv -e .env -- next dev -p 3000",
        "dotenv -e .env next dev --print",
        "dotenv -v A=1 -e .env -- next dev -p 3000",
        "env-cmd -f .env node -p 1",
        "dotenvx run -f .env -- next dev -p 3000",
        "dotenv -c production -e .env -- next start",
    ]);
}

#[test]
fn a_launched_command_is_judged_like_any_command() {
    Project::new().blocks(&[
        "dotenv -- cat -e .env",
        "dotenv cat -e .env",
        "dotenv -e .env -- cat .env",
        "dotenv -e .env -- cat -e .env",
        "dotenv -e .env -- sh -c 'cat .env'",
        "dotenv -e .env -- grep -r KEY .",
        "env-cmd -f .env cat -f .env",
        "dotenvx run -f .env -- cat -f .env",
        "dotenv -p KEY -e .env",
    ]);
}

#[test]
fn every_name_and_runner_of_a_launcher_is_known() {
    Project::new().allows(&[
        "dotenv-cli -e .env -- next dev",
        "npx dotenv-cli -e .env -- next dev",
        "bunx dotenv -e .env -- next dev",
        "pnpx dotenv -e .env -- next dev",
        "pnpm exec dotenv -e .env -- next dev",
        "pnpm dlx dotenv-cli -e .env -- next dev",
        "yarn dotenv -e .env -- next dev",
        "yarn exec dotenv -e .env -- next dev",
        "yarn dlx dotenv-cli -e .env -- next dev",
        "npm exec dotenv -e .env -- next dev",
        "npm exec -- dotenv -e .env -- next dev",
        "dotenv -f .env run -- python app.py",
        "dotenv --file .env run python app.py",
        "dotenv --file=.env run -- python app.py",
    ]);
    Project::new().blocks(&[
        "pnpm exec dotenv -e .env -- cat .env",
        "yarn cat .env",
        "dotenv -f .env list",
        "dotenv -f .env get KEY",
        "dotenv --file=.env get KEY",
        "dotenv -f .env run -- cat .env",
    ]);
}

#[test]
fn a_walk_that_follows_no_links_skips_them() {
    let project = Project::new();
    let secret = project.outside(".env");
    project.remove(".env");
    project.remove("server.pem");
    symlink(secret, project.root.join(".env")).unwrap();
    project.allows(&["grep -r KEY .", "rg -uu KEY"]);
    assert_eq!(project.grep_content(), None);
    project.blocks(&["grep -R KEY .", "rg -uuL KEY", "cat .env"]);
}

#[test]
fn a_link_to_a_file_the_walk_reads_still_counts() {
    let project = Project::new();
    project.put("plain.txt");
    project.remove(".env");
    project.remove("server.pem");
    symlink("plain.txt", project.root.join(".env")).unwrap();
    project.blocks(&["grep -r KEY ."]);
    // The Grep tool reads `plain.txt` as any search does.
    assert!(project.grep_content().is_none());
}

#[test]
fn a_followed_link_out_of_the_repository_keeps_the_ignore_rules() {
    let project = Project::new();
    project.repository(".env\nserver.pem\n");
    let secret = project.outside("key.pem");
    symlink(secret, project.root.join("src/.env.linked")).unwrap();
    match project.bash("rg -L --hidden KEY") {
        Some(Hit::Search { names, .. }) => assert_eq!(names, ["src/.env.linked"]),
        other => panic!("{other:?}"),
    }
    project.repository(".env\nserver.pem\n.env.linked\n");
    project.allows(&["rg -L --hidden KEY"]);
}

/// A committed test certificate must not close `rg --hidden` or the Grep tool:
/// a plain `rg` reads it too.
#[test]
fn a_hidden_search_is_judged_by_the_hidden_files_it_adds() {
    let project = Project::new();
    project.repository(".env\n");
    project.allows(&["rg --hidden KEY", "rg KEY"]);
    assert!(project.grep_content().is_none());
    assert!(project.bash("rg -uu KEY").is_some());
}
