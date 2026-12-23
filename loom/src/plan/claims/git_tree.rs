//! `TreeView` over git plumbing against HEAD.

use std::process::Output;

use anyhow::{bail, Result};

use crate::git::run_git;

use super::{GitTree, TreeView};

/// Maximum git stdout size accepted by [`GitTree`], in bytes (16 MiB).
pub(super) const MAX_GIT_OUTPUT: usize = 16 * 1024 * 1024;

impl GitTree {
    /// Runs git at the root; fails when git cannot run or prints over MAX_GIT_OUTPUT bytes.
    fn run(&self, args: &[&str]) -> Result<Output> {
        let output = run_git(args, &self.root)?;
        if output.stdout.len() > MAX_GIT_OUTPUT {
            bail!("git output over 16 MiB");
        }
        Ok(output)
    }

    fn listed(&self) -> Result<&Vec<String>> {
        if let Some(files) = self.files.get() {
            return Ok(files);
        }
        let output = self.run(&["ls-tree", "-r", "-z", "--full-tree", "--name-only", "HEAD"])?;
        if !output.status.success() {
            bail!(
                "git ls-tree failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        let mut files = nul_split(&output.stdout);
        files.sort();
        Ok(self.files.get_or_init(|| files))
    }

    /// The tracked files holding `word`, from git.
    fn grep(&self, word: &str) -> Result<Vec<String>> {
        let output = self.run(&[
            "grep",
            "-l",
            "-z",
            "-w",
            "-F",
            "--full-name",
            "--no-color",
            // `submodule.recurse` must not add files `ls-tree` does not list.
            "--no-recurse-submodules",
            "-e",
            word,
            "HEAD",
            "--",
        ])?;
        match output.status.code() {
            Some(0) => {
                let mut files: Vec<String> = nul_split(&output.stdout)
                    .into_iter()
                    .filter_map(|line| line.strip_prefix("HEAD:").map(str::to_owned))
                    .collect();
                files.sort();
                files.dedup();
                Ok(files)
            }
            Some(1) if output.stdout.is_empty() => Ok(Vec::new()),
            _ => bail!(
                "git grep failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        }
    }
}

impl TreeView for GitTree {
    fn tracked_files(&self) -> Result<Vec<String>> {
        Ok(self.listed()?.clone())
    }

    fn files_holding_word(&self, word: &str) -> Result<Vec<String>> {
        if word.is_empty() {
            bail!("symbol is empty");
        }
        if word.chars().any(|c| c.is_whitespace() || c.is_control()) {
            bail!("symbol holds whitespace or a control character");
        }
        // A poisoned cache still holds whole entries: each is inserted after its search.
        let mut words = self
            .words
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(files) = words.get(word) {
            return Ok(files.clone());
        }
        let files = self.grep(word)?;
        words.insert(word.to_string(), files.clone());
        Ok(files)
    }

    fn exists(&self, path: &str) -> Result<bool> {
        let files = self.listed()?;
        let path = path.strip_suffix('/').unwrap_or(path);
        if path.is_empty() {
            return Ok(false);
        }
        if files.binary_search_by(|f| f.as_str().cmp(path)).is_ok() {
            return Ok(true);
        }
        let prefix = format!("{path}/");
        let i = files.partition_point(|f| f.as_str() < prefix.as_str());
        Ok(files.get(i).is_some_and(|f| f.starts_with(&prefix)))
    }
}

fn nul_split(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|&b| b == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect()
}
