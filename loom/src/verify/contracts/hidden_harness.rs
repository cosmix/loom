//! Harness files the freeze's listing would silently leave out.
//!
//! The listing of untracked harness files honours the worktree's `.gitignore`
//! files (`WORKTREE_EXCLUDES`), which the implementers can edit, and git
//! lists a repository nested in the worktree as one directory. So the freeze
//! refuses a `harness` match that is ignored now and that the stage base's own
//! rules would not ignore, and a nested repository that may hold a match.
//!
//! Only the effect of the rules counts: every ignored match is listed, and git
//! judges its path under the base's `.gitignore` files alone, laid out in a
//! repository of loom's own ([`ignored_by_base`]). The listing covers the
//! literal leading directories of the `harness` globs, which is the whole
//! working directory for a glob that starts with a wildcard.
//!
//! A directory of installed packages can hold more names than one git listing
//! may, so an ignored directory is listed by its name first. Its files are listed
//! only when a glob may match beneath it and neither the base's rules nor a
//! tool's marker explain it. git cannot re-include a file beneath an ignored
//! directory, so where the base ignores the directory only the files it tracks
//! there count. A directory whose files are still too many refuses by its name.
//!
//! A tool's own directory (a virtual environment, a cache, a build directory)
//! carries a `*` rule of its own and is exempt unless a glob names it
//! ([`ToolDirs`]). A session can plant the marker file that identifies one, so
//! this exemption does not stop a session that hides a harness file on purpose.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use anyhow::Result;

use super::{nul_separated, working_dir_prefix};
use crate::git::changes::read_only;
use crate::git::worktree::WorktreeGit;
use crate::verify::contracts::freeze::refuse;
use crate::verify::contracts::special_walk::escaped;

#[path = "hidden_harness/base_rules.rs"]
mod base_rules;
#[path = "hidden_harness/listing.rs"]
mod listing;
#[path = "hidden_harness/tool_dirs.rs"]
mod tool_dirs;

use base_rules::{ignored_by_base, in_repository, itself};
use listing::{Place, Scope};
use tool_dirs::ToolDirs;

/// In every refusal of this check: the freeze job returns it to the writer.
pub(crate) const HIDDEN_HARNESS_MARK: &str = "is hidden from the freeze by";

/// The most hidden files one refusal names.
const MAX_NAMED: usize = 20;

/// The most directories one listing names, so that they fit a command line.
const MAX_LISTED: usize = 256;

/// The mode git records for a commit of another repository.
const GITLINK: &str = "160000";

/// Refuse when the freeze's listing leaves out a `harness` match under
/// `working_dir`: one ignored by a rule `base` does not have, or one a nested
/// repository may hold.
pub(crate) fn check_hidden_harness(
    repo: &WorktreeGit,
    working_dir: &Path,
    base: &str,
    harness: &[String],
    stage_id: &str,
) -> Result<()> {
    if harness.is_empty() {
        return Ok(());
    }
    let prefix = working_dir_prefix(repo.work_tree(), working_dir)?;
    let scope = Scope {
        repo,
        prefix: &prefix,
        harness,
    };
    let index = scope.index()?;
    let mut nested = scope.nested(&index)?;
    let (mut dirs, mut hidden): (BTreeSet<_>, BTreeSet<_>) =
        scope.ignored()?.into_iter().partition(|path| is_dir(path));
    dirs.retain(|dir| !nested.contains(dir));
    if nested.is_empty() && hidden.is_empty() && dirs.is_empty() {
        return Ok(());
    }

    let base_tree = recorded(&read_only(
        repo,
        &["ls-tree", "-r", "-z", "--full-tree", base],
    )?);
    // A repository the base records is no change of this stage.
    nested.retain(|dir| {
        !base_tree
            .iter()
            .any(|entry| entry.mode == GITLINK && entry.path == dir[..dir.len() - 1])
    });
    let too_large = judge_hidden(&scope, [&index, &base_tree], dirs, &mut hidden)?;
    hidden.retain(|path| !nested.contains(path));
    let (repositories, files): (Vec<_>, Vec<_>) = hidden.into_iter().partition(|p| is_dir(p));
    nested.extend(repositories);
    refuse_hidden(repo, stage_id, &nested, &[too_large, files].concat())
}

/// Add to `hidden` the matches in the ignored `dirs` and leave those that neither
/// the base's rules nor a tool's marker explain; the directories with too many
/// files to list. `index` and `base_tree` are what git records.
fn judge_hidden(
    scope: &Scope<'_>,
    [index, base_tree]: [&[Recorded]; 2],
    mut dirs: BTreeSet<Vec<u8>>,
    hidden: &mut BTreeSet<Vec<u8>>,
) -> Result<Vec<Vec<u8>>> {
    // The base's rules do not speak for a file the base tracks despite them.
    let tracked: BTreeSet<&[u8]> = base_tree.iter().map(|entry| &entry.path[..]).collect();
    let mut tools = ToolDirs::new(scope, [index, base_tree]);
    dirs.retain(|dir| !tools.hold(dir));
    let ignored = ignored_by_base(scope.repo, base_tree, &dirs, itself)?;
    let places: Vec<Place> = dirs
        .iter()
        .flat_map(|dir| match ignored.contains(dir) {
            true => scope.tracked_places(dir, &tracked),
            false => vec![scope.place(dir)],
        })
        .collect();
    let mut too_large = Vec::new();
    for places in places.chunks(MAX_LISTED) {
        scope.files_in(places, hidden, &mut too_large)?;
    }

    hidden.retain(|path| !tools.hold(path));
    let ignored = ignored_by_base(scope.repo, base_tree, hidden, in_repository)?;
    hidden.retain(|path| tracked.contains(&path[..]) || !ignored.contains(path));
    Ok(too_large)
}

/// The one refusal for `nested` repositories and ignored `files`, where a
/// directory stands for more files than loom can list.
fn refuse_hidden(
    repo: &WorktreeGit,
    stage_id: &str,
    nested: &BTreeSet<Vec<u8>>,
    files: &[Vec<u8>],
) -> Result<()> {
    let mut problems: Vec<String> = nested
        .iter()
        .take(MAX_NAMED)
        .map(|dir| {
            format!(
                "{} {HIDDEN_HARNESS_MARK} its own .git: git lists no file of a nested repository",
                escaped(dir)
            )
        })
        .collect();
    let named = &files[..files.len().min(MAX_NAMED - problems.len())];
    for (path, source) in named.iter().zip(rule_sources(repo, named)?) {
        let unlisted = match is_dir(path) {
            true => ", and it holds too many files to look for harness matches in",
            false => "",
        };
        problems.push(format!(
            "{} {HIDDEN_HARNESS_MARK} {source}, although the stage base does not ignore it{unlisted}",
            escaped(path)
        ));
    }
    let more = nested.len() + files.len() - problems.len();
    if more > 0 {
        problems.push(format!("{more} more harness matches are hidden"));
    }
    let fix = match (nested.is_empty(), files.is_empty()) {
        (true, _) => "Remove the ignore rule that hides each file, or move the file, then",
        (false, true) => "Remove the .git inside each directory, or move the directory, then",
        (false, false) => {
            "Remove the ignore rule that hides each file and the .git inside each directory, \
             or move them, then"
        }
    };
    refuse(stage_id, problems, fix)
}

/// Whether git listed `path` as a directory: a nested repository, or in a
/// listing with `--directory` any directory that holds ignored files alone.
fn is_dir(path: &[u8]) -> bool {
    path.ends_with(b"/")
}

fn as_path(bytes: &[u8]) -> &Path {
    Path::new(OsStr::from_bytes(bytes))
}

/// One path of the index or of a tree.
struct Recorded {
    mode: String,
    id: String,
    path: Vec<u8>,
}

/// The entries of `ls-tree -z` (`<mode> <type> <id>\t<path>`) or
/// `ls-files --stage -z` (`<mode> <id> <stage>\t<path>`).
fn recorded(listing: &[u8]) -> Vec<Recorded> {
    nul_separated(listing)
        .filter_map(|entry| {
            let tab = entry.iter().position(|byte| *byte == b'\t')?;
            let fields = std::str::from_utf8(&entry[..tab]).ok()?;
            // Longer than an object type and a stage number.
            let id = fields.split(' ').skip(1).max_by_key(|field| field.len())?;
            Some(Recorded {
                mode: fields.split(' ').next()?.to_string(),
                id: id.to_string(),
                path: entry[tab + 1..].to_vec(),
            })
        })
        .collect()
}

/// The `.gitignore` the worktree ignores each of `paths` by, to name in a
/// refusal; "an ignore rule" where git does not say.
fn rule_sources(repo: &WorktreeGit, paths: &[Vec<u8>]) -> Result<Vec<String>> {
    let unnamed = || "an ignore rule".to_string();
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let shown: Vec<_> = paths
        .iter()
        .map(|path| format!("./{}", String::from_utf8_lossy(path)))
        .collect();
    let mut args = vec!["-c", "core.quotePath=false", "check-ignore", "--no-index"];
    args.extend(["--verbose", "--non-matching", "--"]);
    args.extend(shown.iter().map(String::as_str));
    let output = repo.run(&args)?;
    // One line per path, `<source>:<line>:<pattern>\t<path>`, with a control
    // character quoted and an empty source for a path no rule ignores.
    let output = String::from_utf8_lossy(&output.stdout);
    let mut sources: Vec<String> = output
        .lines()
        .map(|line| match line.split(':').next() {
            Some(source) if !source.is_empty() => source.to_string(),
            _ => unnamed(),
        })
        .collect();
    sources.resize_with(paths.len(), unnamed);
    Ok(sources)
}

#[cfg(test)]
#[path = "hidden_harness_tests.rs"]
mod tests;
