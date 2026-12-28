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
    /// The command touches the user's allow list.
    AllowList,
}

const ADVICE: &str = "Sensitive files are closed to agents. Do not look for another way to read it. Ask the user for the specific non-secret value or the variable names you need, or read a committed template such as .env.example. The user can allow a path by running: loom config -k guard.sensitive_files_allow '<glob>'";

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
                " LOOM: BLOCKED - guard.sensitive_files_allow is the user's own setting. Tell the user which file you need and why, and let them change it.".to_owned(),
                "guard.sensitive_files_allow".to_owned(),
            ),
        };
        Block::new(rule, message)
            .with_subject(subject)
            .with_tool(tool)
    }
}
