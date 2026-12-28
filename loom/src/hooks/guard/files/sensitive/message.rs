//! What a refusal tells the agent.

use super::super::super::verdict::Block;

/// What the guard found in a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Hit {
    /// The call opens the sensitive file `path`.
    File { path: String },
    /// A recursive search of `root` reads the sensitive files `names`;
    /// `flags` is the option text that leaves them out.
    Search {
        root: String,
        names: Vec<String>,
        flags: String,
    },
    /// The command names one of the user's guard settings, or opens their editor.
    AllowList,
}

const ADVICE: &str = "Sensitive files are closed to agents. Do not look for another way to read it. Ask the user for the specific non-secret value or the variable names you need, or read a committed template such as .env.example. The user can add the file to guard.sensitive_files_allow in `loom config` or on the web settings page.";

impl Hit {
    pub(super) fn block(self, tool: &str) -> Block {
        let (rule, message, subject) = match self {
            Hit::File { path } => (
                "sensitive-file",
                format!(" LOOM: BLOCKED - this call opens {path}. {ADVICE}"),
                path,
            ),
            Hit::Search { root, names, flags } => (
                "sensitive-file",
                format!(
                    " LOOM: BLOCKED - this recursive search of {root} reads {}. Exclude it with {flags} and run the search again. {ADVICE}",
                    names.join(", ")
                ),
                names
                    .first()
                    .map_or(root.clone(), |name| format!("{root}/{name}")),
            ),
            Hit::AllowList => (
                "allow-list",
                " LOOM: BLOCKED - the guard settings (guard.*) and the loom config editor are the user's own. Tell the user which file you need and why, and let them change the setting. Other settings are open with loom config --list and loom config -k <key>.".to_owned(),
                "loom config guard.*".to_owned(),
            ),
        };
        Block::new(rule, message)
            .with_subject(subject)
            .with_tool(tool)
    }
}
