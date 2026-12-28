//! The file tools and `apply_patch`.

use std::path::Path;

use serde_json::Value;

use super::surfaces::{Surfaces, Touch};
use super::{contents, refuse, After, Refusal};
use crate::hooks::guard::context::Context;

/// Stands for contents the payload does not carry, which may be anything.
const UNSEEN: &str = "hooks";

pub(super) fn judge(surfaces: &Surfaces, ctx: &Context, dir: Option<&Path>) -> Option<Refusal> {
    let tool = ctx.tool_name();
    if !matches!(tool, "Edit" | "MultiEdit" | "Write" | "NotebookEdit") {
        return None;
    }
    let input = ctx.tool_input();
    ["file_path", "notebook_path"]
        .iter()
        .filter_map(|key| input[key].as_str().filter(|path| !path.is_empty()))
        .flat_map(|path| surfaces.reached(dir, path, false, Touch::WRITTEN))
        .find_map(|found| {
            let file = found.shared.as_ref().and_then(|(_, file)| file.as_deref());
            let after = file.map_or(After::Unknown, |file| result(tool, input, file));
            refuse(found, &after, &new_text(tool, input))
        })
}

/// The text of `file` once the call ran.
fn result(tool: &str, input: &Value, file: &Path) -> After {
    if tool == "Write" {
        return input["content"]
            .as_str()
            .map_or(After::Unknown, |text| After::Text(text.to_owned()));
    }
    let before = contents(file).unwrap_or_default();
    let edits = edits(tool, input);
    let edited = edits
        .iter()
        .try_fold(before, |text, edit| edited(&text, edit));
    edited
        .filter(|_| !edits.is_empty())
        .map_or(After::Unknown, After::Text)
}

fn edits<'v>(tool: &str, input: &'v Value) -> Vec<&'v Value> {
    match tool {
        "Edit" => vec![input],
        "MultiEdit" => input["edits"].as_array().into_iter().flatten().collect(),
        _ => Vec::new(),
    }
}

/// `text` after one replacement; `None` when the old string is not in it, or is
/// there several times and one of them is meant.
fn edited(text: &str, edit: &Value) -> Option<String> {
    let (old, new) = (edit["old_string"].as_str()?, edit["new_string"].as_str()?);
    if old.is_empty() {
        return text.is_empty().then(|| new.to_owned());
    }
    let every = edit["replace_all"].as_bool() == Some(true);
    let found = text.matches(old).count();
    (found == 1 || (every && found > 1)).then(|| text.replace(old, new))
}

/// The replaced and the new text of the call.
fn new_text(tool: &str, input: &Value) -> String {
    if tool == "Write" {
        return input["content"].as_str().unwrap_or(UNSEEN).to_owned();
    }
    let texts: Option<Vec<&str>> = edits(tool, input)
        .iter()
        .flat_map(|edit| [edit["old_string"].as_str(), edit["new_string"].as_str()])
        .collect();
    texts
        .filter(|texts| !texts.is_empty())
        .map_or(UNSEEN.to_owned(), |texts| texts.join("\n"))
}

/// One file of a patch.
struct Section<'p> {
    path: &'p str,
    after: After,
    /// The lines of the change.
    said: String,
}

/// The first protected file a patch adds, updates, deletes or moves.
pub(super) fn patch(surfaces: &Surfaces, patch: &str, dir: Option<&Path>) -> Option<Refusal> {
    sections(patch).into_iter().find_map(|section| {
        surfaces
            .reached(dir, section.path, false, Touch::WRITTEN)
            .into_iter()
            .find_map(|found| refuse(found, &section.after, &section.said))
    })
}

fn sections(patch: &str) -> Vec<Section<'_>> {
    let mut sections: Vec<Section> = Vec::new();
    for line in patch.lines() {
        let header = |name: &str| line.strip_prefix(name).map(str::trim_end);
        let new = |path, after, said: &str| Section {
            path,
            after,
            said: said.to_owned(),
        };
        if let Some(path) = header("*** Update File: ") {
            sections.push(new(path, After::Unknown, ""));
        } else if let Some(path) = header("*** Add File: ").or(header("*** Delete File: ")) {
            sections.push(new(path, After::Text(String::new()), ""));
        } else if let Some(path) = header("*** Move to: ") {
            // The moved file leaves its path, and nothing shows its text.
            if let Some(source) = sections.last_mut() {
                source.said.push_str(UNSEEN);
            }
            sections.push(new(path, After::Unknown, UNSEEN));
        } else if let Some(section) = sections.last_mut() {
            section.said.push_str(line);
            section.said.push('\n');
            if let (After::Text(text), Some(added)) = (&mut section.after, line.strip_prefix('+')) {
                text.push_str(added);
                text.push('\n');
            }
        }
    }
    sections
}
