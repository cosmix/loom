//! The file tools and `apply_patch`.

use std::path::Path;

use serde_json::Value;

use super::super::super::context::Context;
use super::judge::{Judge, Rule};
use super::message::Hit;
use super::names::{selects_path, split_globs, Scope};
use super::recursive::{reached, Walk};

pub(super) fn judge(judge: &Judge, ctx: &Context, dir: Option<&Path>) -> Option<Hit> {
    let input = ctx.tool_input();
    let text = |key: &str| input_text(input, key);
    let path = match ctx.tool_name() {
        "Read" | "Edit" | "MultiEdit" | "NotebookEdit" => ["file_path", "notebook_path"]
            .into_iter()
            .filter_map(text)
            .find_map(|path| judge.path(dir, path, Rule::Named)),
        // A new env file made from a template is allowed; replacing one would
        // destroy the user's values.
        "Write" => judge.path(dir, text("file_path")?, Rule::Exists),
        "Grep" => {
            let named = text("path")
                .and_then(|path| judge.path(dir, path, Rule::Named))
                .or_else(|| judge.filter(text("glob")?));
            if named.is_none() {
                return grep_of_directory(judge, ctx, dir);
            }
            named
        }
        _ => None,
    };
    path.map(|path| Hit::File { path })
}

fn input_text<'v>(input: &'v Value, key: &str) -> Option<&'v str> {
    input[key].as_str().filter(|text| !text.is_empty())
}

/// A `Grep` that prints the lines of a directory's files. It runs ripgrep with
/// hidden files on and ignore files honoured, so it reads an env file git does
/// not ignore. The other output modes, the default among them, print no
/// contents, and a type filter selects source files alone.
fn grep_of_directory(judge: &Judge, ctx: &Context, dir: Option<&Path>) -> Option<Hit> {
    let input = ctx.tool_input();
    if input_text(input, "output_mode") != Some("content") || input_text(input, "type").is_some() {
        return None;
    }
    let root = judge.directory_at(dir, input_text(input, "path").unwrap_or("."))?;
    let globs: Vec<String> = split_globs(input_text(input, "glob").unwrap_or("")).collect();
    // As for `rg --hidden`: a file that is not hidden is read by any search.
    let reads = |name: &str| name.starts_with('.') && grep_selects(&globs, name);
    let walk = Walk {
        root: &root,
        reads: &reads,
        skips_ignored: true,
        deep: false,
        follows: false,
    };
    let names = reached(judge, ctx, &walk);
    (!names.is_empty()).then(|| Hit::Search {
        root: root.display().to_string(),
        flags: grep_exclusions(&names),
        names,
    })
}

fn grep_selects(globs: &[String], name: &str) -> bool {
    let (excluding, including): (Vec<&String>, Vec<&String>) =
        globs.iter().partition(|glob| glob.starts_with('!'));
    let matches = |glob: &str| selects_path(glob, name, Scope::Any);
    (including.is_empty() || including.iter().any(|glob| matches(glob)))
        && !excluding.iter().any(|glob| matches(&glob[1..]))
}

/// The `glob` parameter that leaves `names` out.
fn grep_exclusions(names: &[String]) -> String {
    let mut globs: Vec<String> = names
        .iter()
        .map(|name| match name.starts_with(".env") {
            true => "!.env*".to_owned(),
            false => format!("!{name}"),
        })
        .collect();
    globs.dedup();
    format!("the glob '{}' or a narrower path", globs.join(" "))
}

/// The first existing sensitive file a patch changes, removes, replaces or
/// moves onto. The patch text is the one `loom-hooks/codex-apply-patch.sh` reads.
pub(super) fn patch(judge: &Judge, patch: &str, dir: Option<&Path>) -> Option<Hit> {
    const HEADERS: [&str; 4] = [
        "*** Add File: ",
        "*** Update File: ",
        "*** Delete File: ",
        "*** Move to: ",
    ];
    patch
        .lines()
        .filter_map(|line| HEADERS.iter().find_map(|header| line.strip_prefix(header)))
        .find_map(|path| judge.path(dir, path.trim_end(), Rule::Exists))
        .map(|path| Hit::File { path })
}
