//! SQLite records for comment threads, passage anchors and suggestions.

use super::super::sql::select_rows;
use crate::plan_server::records::{FeatureTable, SchemaPart};

mod anchors;
mod replies;
mod suggestions;
mod threads;

pub use anchors::{
    anchors_of, anchors_of_threads, insert_anchor, set_anchor, AnchorPlacement, AnchorRow,
};
pub use replies::{comments_of, delete_comment, edit_comment, insert_comment, CommentRow};
pub use suggestions::{
    accepting_ids, answer_suggestion, changed_consent, insert_suggestion, suggestion,
    SuggestionRow, SuggestionState,
};
pub use threads::{
    insert_thread, set_state, thread, threads_of, touch, Placement, ThreadKind, ThreadRow,
    ThreadState,
};

pub const SCHEMA: SchemaPart = SchemaPart {
    name: "comments",
    sql: "CREATE TABLE comment_threads (id TEXT PRIMARY KEY, feature TEXT NOT NULL,
            doc_key TEXT NOT NULL, doc_path TEXT NOT NULL, kind TEXT NOT NULL,
            placement TEXT NOT NULL, summary_id TEXT, summary_quote TEXT, state TEXT NOT NULL,
            resolved_by TEXT, resolved_at TEXT, created_by TEXT NOT NULL, created_at TEXT NOT NULL,
            last_activity_at TEXT NOT NULL);
        CREATE TABLE thread_anchors (id TEXT PRIMARY KEY, thread TEXT NOT NULL,
            feature TEXT NOT NULL, ord INTEGER NOT NULL, doc_key TEXT NOT NULL, doc_path TEXT NOT NULL,
            quote TEXT NOT NULL, anchor_start INTEGER NOT NULL, anchor_end INTEGER NOT NULL,
            anchor_version TEXT, placement TEXT NOT NULL, UNIQUE (thread, ord));
        CREATE TABLE comments (id TEXT PRIMARY KEY, thread TEXT NOT NULL, feature TEXT NOT NULL,
            author TEXT NOT NULL, body TEXT NOT NULL, mentions_json TEXT NOT NULL,
            created_at TEXT NOT NULL, edited_at TEXT, deleted INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE suggestions (id TEXT PRIMARY KEY, comment TEXT NOT NULL, thread TEXT NOT NULL,
            feature TEXT NOT NULL, against_text TEXT NOT NULL, replacement TEXT NOT NULL,
            state TEXT NOT NULL, answered_by TEXT, answered_at TEXT, version TEXT);
        CREATE INDEX comment_threads_feature_doc_key ON comment_threads (feature, doc_key);
        CREATE INDEX thread_anchors_thread ON thread_anchors (thread);
        CREATE INDEX thread_anchors_feature_doc_key ON thread_anchors (feature, doc_key);
        CREATE INDEX comments_thread ON comments (thread);
        CREATE INDEX comments_author ON comments (author);
        CREATE INDEX comment_threads_created_by ON comment_threads (created_by);
        CREATE INDEX suggestions_comment ON suggestions (comment);
        CREATE INDEX suggestions_thread ON suggestions (thread);
        CREATE TABLE comment_mentions (person TEXT NOT NULL, comment TEXT NOT NULL,
            feature TEXT NOT NULL, PRIMARY KEY (person, comment)) WITHOUT ROWID;
        CREATE INDEX comment_mentions_comment ON comment_mentions (comment);
        CREATE TRIGGER comments_mention_rows AFTER INSERT ON comments BEGIN
            INSERT OR IGNORE INTO comment_mentions (person, comment, feature)
            SELECT value, NEW.id, NEW.feature FROM json_each(NEW.mentions_json);
        END;
        CREATE TRIGGER comments_mention_rows_edit AFTER UPDATE OF mentions_json ON comments BEGIN
            DELETE FROM comment_mentions WHERE comment = OLD.id;
            INSERT OR IGNORE INTO comment_mentions (person, comment, feature)
            SELECT value, NEW.id, NEW.feature FROM json_each(NEW.mentions_json);
        END;",
    feature_tables: &[
        FeatureTable {
            table: "comment_threads",
            column: "feature",
        },
        FeatureTable {
            table: "thread_anchors",
            column: "feature",
        },
        FeatureTable {
            table: "comments",
            column: "feature",
        },
        FeatureTable {
            table: "suggestions",
            column: "feature",
        },
        FeatureTable {
            table: "comment_mentions",
            column: "feature",
        },
    ],
};

#[cfg(test)]
mod tests;
