use anyhow::{Context, Result};
use rusqlite::{params, Connection, Row, Transaction};

use super::select_rows;
use crate::plan_server::hosted::identity::PersonId;

record_enum!(PromptAnswer {
    Allowed => "allowed",
    Denied => "denied",
    Stopped => "stopped",
    Withdrawn => "withdrawn",
    Timeout => "timeout",
    TurnEnded => "turn_ended",
});

#[derive(Clone, Debug)]
pub struct NewPrompt {
    pub id: String,
    pub chat: String,
    pub feature: String,
    pub turn: String,
    pub asker: PersonId,
    pub tool: String,
    pub card_json: String,
    pub opened_at: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PromptRow {
    pub id: String,
    pub chat: String,
    pub feature: String,
    pub turn: String,
    pub asker: PersonId,
    pub tool: String,
    pub card_json: String,
    pub opened_at: String,
    pub answer: Option<PromptAnswer>,
    pub answered_by: Option<PersonId>,
    pub note: Option<String>,
    pub answered_at: Option<String>,
    pub raised_at: Option<String>,
}

impl PromptRow {
    pub(in crate::plan_server::collab::rooms) fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            chat: row.get("chat")?,
            feature: row.get("feature")?,
            turn: row.get("turn")?,
            asker: PersonId(row.get("asker")?),
            tool: row.get("tool")?,
            card_json: row.get("card_json")?,
            opened_at: row.get("opened_at")?,
            answer: row.get("answer")?,
            answered_by: row.get::<_, Option<String>>("answered_by")?.map(PersonId),
            note: row.get("note")?,
            answered_at: row.get("answered_at")?,
            raised_at: row.get("raised_at")?,
        })
    }
}

pub fn insert_prompt(tx: &Transaction<'_>, prompt: &NewPrompt) -> Result<()> {
    tx.execute(
        "INSERT INTO chat_prompts (id, chat, feature, turn, asker, tool, card_json, opened_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            prompt.id,
            prompt.chat,
            prompt.feature,
            prompt.turn,
            prompt.asker.0,
            prompt.tool,
            prompt.card_json,
            prompt.opened_at,
        ],
    )
    .context("insert chat prompt")?;
    Ok(())
}

pub fn answer_prompt(
    tx: &Transaction<'_>,
    id: &str,
    answer: PromptAnswer,
    answered_by: Option<&PersonId>,
    note: Option<&str>,
    at: &str,
) -> Result<bool> {
    let changed = tx
        .execute(
            "UPDATE chat_prompts SET answer = ?2, answered_by = ?3, note = ?4, answered_at = ?5
             WHERE id = ?1 AND answer IS NULL",
            params![
                id,
                answer.as_str(),
                answered_by.map(|person| &person.0),
                note,
                at
            ],
        )
        .context("answer chat prompt")?;
    Ok(changed == 1)
}

pub fn open_prompts(conn: &Connection) -> Result<Vec<PromptRow>> {
    select_rows(
        conn,
        "SELECT * FROM chat_prompts WHERE answer IS NULL ORDER BY opened_at, id",
        [],
        PromptRow::read,
    )
    .context("list open chat prompts")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::collab::rooms::records::SCHEMA;

    const OPENED: &str = "2026-12-05T10:00:00Z";
    const ANSWERED: &str = "2026-12-05T10:01:00Z";

    fn new_prompt() -> NewPrompt {
        NewPrompt {
            id: "prompt".into(),
            chat: "room".into(),
            feature: "alpha".into(),
            turn: "turn".into(),
            asker: PersonId("ada".into()),
            tool: "tool".into(),
            card_json: "{}".into(),
            opened_at: OPENED.into(),
        }
    }

    #[test]
    fn test_answer_prompt_preserves_the_first_answer() -> Result<()> {
        let mut conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA.sql)?;
        let tx = conn.transaction()?;
        let prompt = new_prompt();
        insert_prompt(&tx, &prompt)?;
        tx.execute("UPDATE chat_prompts SET raised_at = ?1", [OPENED])?;
        let open = open_prompts(&tx)?;
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].asker, prompt.asker);
        assert_eq!(open[0].tool, prompt.tool);
        assert_eq!(open[0].card_json, prompt.card_json);
        assert_eq!(open[0].raised_at.as_deref(), Some(OPENED));
        assert_eq!(open[0].answer, None);
        let by = PersonId("bea".into());
        assert!(answer_prompt(
            &tx,
            &prompt.id,
            PromptAnswer::Allowed,
            Some(&by),
            Some("yes"),
            ANSWERED
        )?);
        assert!(!answer_prompt(
            &tx,
            &prompt.id,
            PromptAnswer::Denied,
            None,
            None,
            OPENED
        )?);
        assert!(!answer_prompt(
            &tx,
            "missing",
            PromptAnswer::Denied,
            None,
            None,
            OPENED
        )?);
        tx.commit()?;
        assert!(open_prompts(&conn)?.is_empty());
        let closed = conn.query_row("SELECT * FROM chat_prompts", [], PromptRow::read)?;
        assert_eq!(closed.answer, Some(PromptAnswer::Allowed));
        assert_eq!(closed.answered_by, Some(by));
        assert_eq!(closed.note.as_deref(), Some("yes"));
        assert_eq!(closed.answered_at.as_deref(), Some(ANSWERED));
        assert_eq!(closed.raised_at.as_deref(), Some(OPENED));
        Ok(())
    }
}
