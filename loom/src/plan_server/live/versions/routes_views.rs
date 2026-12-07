use std::collections::HashMap;

use super::super::{CreditRole, VersionKind, VersionRow};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::author::Author;
use crate::plan_server::records::people;
use crate::plan_server::wire::history::{self, AuthorView, VersionView};

/// Cache the display names used in one history response.
pub(super) struct Authors<'a> {
    ctx: &'a PlanContext,
    names: HashMap<PersonId, String>,
}

impl<'a> Authors<'a> {
    pub(super) fn new(ctx: &'a PlanContext) -> Self {
        Self {
            ctx,
            names: HashMap::new(),
        }
    }

    fn person(&mut self, id: &PersonId) -> history::Person {
        let name = self.names.entry(id.clone()).or_insert_with(|| {
            self.ctx
                .hosted()
                .and_then(|hosted| people::get(&hosted.records, id).ok().flatten())
                .map_or_else(|| people::UNNAMED.into(), |person| person.display_name)
        });
        history::Person {
            id: id.0.clone(),
            name: name.clone(),
        }
    }

    pub(super) fn author(&mut self, author: &Author, git_author: Option<&str>) -> AuthorView {
        match author {
            Author::Person(id) => {
                let history::Person { id, name } = self.person(id);
                AuthorView::Person { id, name }
            }
            Author::Claude { chat, asker, .. } => AuthorView::Claude {
                chat: chat.clone(),
                asker: asker.as_ref().map(|id| self.person(id)),
            },
            Author::Suggestion {
                suggester,
                accepted_by,
                ..
            } => AuthorView::Suggestion {
                suggester: self.person(suggester),
                accepted_by: self.person(accepted_by),
            },
            Author::Repository => AuthorView::Repository {
                name: git_author.map(str::to_owned),
            },
        }
    }

    pub(super) fn version(&mut self, row: VersionRow, checkpoints: usize) -> VersionView {
        let restored = match &row.kind {
            VersionKind::Restore { from, block, .. } => Some(history::Restored {
                version: from.0.clone(),
                block: block.is_some(),
            }),
            _ => None,
        };
        let (kind, chat, settled) = version_kind(row.kind, row.commit.is_some());
        let git_author = row.commit.as_ref().map(|commit| commit.author.as_str());
        let people = row
            .people
            .into_iter()
            .map(|credit| history::Credit {
                role: credit_role(credit.role),
                author: self.author(&credit.author, git_author),
            })
            .collect();
        VersionView {
            id: row.id.0,
            kind,
            made_at: row.made_at,
            people,
            chat,
            added: row.added,
            removed: row.removed,
            settled,
            restored,
            checkpoints,
            group: row.group.0,
            commit: row.commit.map(|commit| history::CommitInfo {
                author: commit.author,
                short_id: commit.short_id,
                message: commit.message,
            }),
        }
    }
}

fn version_kind(
    kind: VersionKind,
    commit: bool,
) -> (history::VersionKind, Option<String>, Option<bool>) {
    use history::VersionKind as View;
    match kind {
        VersionKind::Edit { .. } => (View::Edit, None, None),
        VersionKind::ClaudeTurn { chat, .. } => (View::ClaudeTurn, Some(chat), None),
        VersionKind::Settle { settled, .. } => (View::Settle, None, Some(settled)),
        VersionKind::Restore { .. } => (View::Restore, None, None),
        VersionKind::RepositoryChange if commit => (View::Commit, None, None),
        VersionKind::RepositoryChange => (View::RepositoryChange, None, None),
    }
}

fn credit_role(role: CreditRole) -> history::CreditRole {
    use history::CreditRole as View;
    match role {
        CreditRole::Contributor => View::Contributor,
        CreditRole::Asker => View::Asker,
        CreditRole::Restorer => View::Restorer,
        CreditRole::Settler => View::Settler,
        CreditRole::Suggester => View::Suggester,
        CreditRole::Accepter => View::Accepter,
    }
}
