//! SQLite records for hosted chat rooms.

use super::super::sql::select_rows;
use crate::plan_server::records::{FeatureTable, SchemaPart};

mod chats;
mod messages;
mod prompts;
mod returned;
mod turns;

pub use chats::{
    chat, chats_of, end_chat, insert_chat, set_chat_session, set_chat_state, ChatRecord, ChatState,
    NewChat,
};
pub use messages::{
    insert_message, last_counted_message, messages, queued, set_message_state, set_message_viewed,
    MessageRow, MessageState, NewMessage,
};
pub use prompts::{answer_prompt, insert_prompt, open_prompts, NewPrompt, PromptAnswer, PromptRow};
pub use returned::{insert_returned, take_returned, ReturnedRow};
#[cfg(test)]
pub use turns::running_turns;
pub use turns::{insert_turn, set_turn_items, turns, update_turn, NewTurn, TurnOutcome, TurnRow};

pub const SCHEMA: SchemaPart = SchemaPart {
    name: "rooms",
    sql: "CREATE TABLE chats (id TEXT PRIMARY KEY, feature TEXT NOT NULL, plan TEXT,
            name TEXT NOT NULL, offer TEXT, started_by TEXT NOT NULL, started_at TEXT NOT NULL,
            state TEXT NOT NULL, session TEXT, ended_by TEXT, ended_at TEXT, end_cause TEXT,
            last_message_at TEXT, last_reply_at TEXT, last_reply_excerpt TEXT,
            start_client_id TEXT, UNIQUE (feature, started_by, start_client_id));
        CREATE TABLE chat_messages (id TEXT PRIMARY KEY, chat TEXT NOT NULL, feature TEXT NOT NULL,
            seq INTEGER NOT NULL, author TEXT NOT NULL, client_id TEXT NOT NULL, text TEXT NOT NULL,
            attachments_json TEXT NOT NULL, to_claude INTEGER NOT NULL, mentions_json TEXT NOT NULL,
            note TEXT, state TEXT NOT NULL, turn TEXT, at TEXT NOT NULL, bridge_item TEXT,
            bridge_session TEXT, viewed_json TEXT, UNIQUE (chat, author, client_id),
            UNIQUE (chat, seq));
        CREATE TABLE chat_turns (id TEXT PRIMARY KEY, chat TEXT NOT NULL, feature TEXT NOT NULL,
            asker TEXT NOT NULL, message TEXT NOT NULL, started_at TEXT NOT NULL, ended_at TEXT,
            outcome TEXT NOT NULL, stopped_by TEXT, items_json TEXT NOT NULL, turn_key TEXT);
        CREATE TABLE chat_prompts (id TEXT PRIMARY KEY, chat TEXT NOT NULL, feature TEXT NOT NULL,
            turn TEXT NOT NULL, asker TEXT NOT NULL, tool TEXT NOT NULL, card_json TEXT NOT NULL,
            opened_at TEXT NOT NULL, answer TEXT, answered_by TEXT, note TEXT, answered_at TEXT,
            raised_at TEXT);
        CREATE TABLE chat_returned (chat TEXT NOT NULL, feature TEXT NOT NULL, person TEXT NOT NULL,
            message TEXT NOT NULL, text TEXT NOT NULL, at TEXT NOT NULL, PRIMARY KEY (chat, message));
        CREATE INDEX chat_messages_chat_seq ON chat_messages (chat, seq);
        CREATE INDEX chat_turns_chat ON chat_turns (chat);
        CREATE INDEX chat_prompts_asker_answer ON chat_prompts (asker, answer);
        CREATE TABLE chat_mentions (person TEXT NOT NULL, message TEXT NOT NULL,
            feature TEXT NOT NULL, PRIMARY KEY (person, message)) WITHOUT ROWID;
        CREATE TRIGGER chat_messages_mention_rows AFTER INSERT ON chat_messages BEGIN
            INSERT OR IGNORE INTO chat_mentions (person, message, feature)
            SELECT value, NEW.id, NEW.feature FROM json_each(NEW.mentions_json);
        END;",
    feature_tables: &[
        FeatureTable {
            table: "chats",
            column: "feature",
        },
        FeatureTable {
            table: "chat_messages",
            column: "feature",
        },
        FeatureTable {
            table: "chat_turns",
            column: "feature",
        },
        FeatureTable {
            table: "chat_prompts",
            column: "feature",
        },
        FeatureTable {
            table: "chat_returned",
            column: "feature",
        },
        FeatureTable {
            table: "chat_mentions",
            column: "feature",
        },
    ],
};

#[cfg(test)]
mod tests;
