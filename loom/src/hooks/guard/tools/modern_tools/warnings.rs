use super::families::Family;
use crate::hooks::guard::context::Context;

pub(super) fn text(ctx: &Context, family: Family) -> String {
    match family {
        Family::Grep if ctx.find_program("rg").is_none() => {
            "CLAUDE.md rule 8 prefers 'rg' (ripgrep) over 'grep', but ripgrep is not installed on this machine. Proceed with grep for this search and tell the user to install ripgrep (apt install ripgrep / brew install ripgrep)."
        }
        Family::Grep => {
            r#"STOP — do NOT run this 'grep' command. CLAUDE.md rule 8 bans 'grep' in this project. Cancel it and redo the search NOW with 'rg' (ripgrep). Translate before retrying: grep -rn "pat" path → rg -n "pat" path. For where a symbol is defined or used, ask the graph first: loom map --find-all <symbol>, loom map --impact <symbol>."#
        }
        Family::Find if ctx.find_program("fd").is_none() => {
            "CLAUDE.md rule 8 prefers 'fd' over 'find', but fd is not installed on this machine. Proceed with find for this search and tell the user to install fd (apt install fd-find, then symlink fdfind to fd / brew install fd)."
        }
        Family::Find => {
            r#"STOP — do NOT run this 'find' command. CLAUDE.md rule 8 bans 'find' in this project. Cancel it and redo the search NOW with 'fd'. Translate before retrying: find . -name "*.txt" → fd -e txt. For where a symbol is defined or used, ask the graph first: loom map --find-all <symbol>, loom map --impact <symbol>."#
        }
        Family::Cat => {
            "CLAUDE.md rule 8 prefers the Read tool over 'cat' for reading a single file. Use the Read tool instead."
        }
        Family::Sed => {
            "CLAUDE.md rule 8 prefers the Edit tool over 'sed -i' for in-place file edits. Use the Edit tool instead."
        }
        Family::Ls => {
            "CLAUDE.md rule 8 prefers 'fd' over 'ls' for listing files at a path. Use fd instead."
        }
        Family::Head | Family::Tail => {
            let base = family.key();
            return format!("CLAUDE.md rule 8 prefers the Read tool over '{base}' with a file argument. Reserve '{base}' for filtering another command's piped stdout, and use the Read tool to read a file.");
        }
    }
    .to_owned()
}
