//! Hosted feature roles, actions and route targets.

use serde::{Deserialize, Serialize};

mod table;
mod target;

pub use table::{permits, role_for_open_target};
pub use target::resolve;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod table_tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureRole {
    Viewer,
    Commenter,
    Editor,
    Owner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    SeeFeature,
    ReadDocuments,
    SeePresence,
    SeeRoles,
    JoinChat,
    StopTurn,
    ReadComments,
    ReadHistory,
    PostToPeople,
    StartThread,
    AttachSuggestion,
    EditOwnComment,
    ResolveThread,
    Approve,
    EditDocuments,
    DecideSuggestion,
    StartChat,
    AddressClaude,
    AnswerOwnPrompt,
    AnswerOrphanPrompt,
    EndChat,
    RestoreVersion,
    TriageFindings,
    RequestReview,
    MarkSettled,
    CommitChanges,
    GrantRoles,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Feature(String),
    Standalone,
    ProjectWide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetFrom {
    /// A feature slug in the named query parameter.
    Query(&'static str),
    /// A path relative to `doc/` in the named query parameter.
    DocQuery(&'static str),
    /// A repository-relative path starting with `doc/` in the named query parameter.
    RepoDocQuery(&'static str),
    /// A feature slug after the given request path prefix.
    PathTail(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteAccess {
    Open,
    Feature { action: Action, from: TargetFrom },
    Handler,
    SoloOnly,
}
