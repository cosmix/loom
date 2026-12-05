//! Check the addressed post's delivery size and slash command.

use std::sync::PoisonError;

use anyhow::{bail, Result};

use super::super::compose::{self, Delivery, RoomLine};
use super::super::opening::OpeningBudget;
use super::super::records::{ChatRecord, ChatState};
use super::Post;
use crate::plan_server::context::PlanContext;
use crate::plan_session::attachments::{format_message, Attachment};
use crate::plan_session::commands::CommandTable;
use crate::plan_session::input::{check_alone, check_send};

impl Post {
    pub(super) fn check_budget(
        &self,
        ctx: &PlanContext,
        chat: Option<&ChatRecord>,
        line: &RoomLine,
        attachments: &[Attachment],
    ) -> Result<()> {
        let opening = match chat {
            Some(chat) => OpeningBudget::for_chat(ctx, chat)?,
            None => OpeningBudget::new(
                ctx,
                &self.feature,
                self.offer.as_deref(),
                ChatState::Starting,
            )?,
        };
        let block = format_message("", attachments);
        let block = block.strip_prefix("\n\n").unwrap_or(&block);
        match opening.delivery(&[], line, block) {
            Delivery::Slash(command) => {
                check_alone(&command, attachments.len())?;
                let table = ctx
                    .services()
                    .bridge()
                    .and_then(|b| b.command_cell(chat?.session.as_deref()?));
                if let Some(table) = table {
                    check_send(
                        &command,
                        &table.read().unwrap_or_else(PoisonError::into_inner),
                    )?;
                } else {
                    check_send(&command, &CommandTable::loading())?;
                }
            }
            Delivery::TooLong => {
                if !attachments.is_empty() {
                    if let Delivery::Slash(command) = compose::delivery(&[], line, "") {
                        check_alone(&command, attachments.len())?;
                    }
                }
                bail!("This message is too long for Claude.");
            }
            Delivery::Block(_) => {}
        }
        Ok(())
    }
}
