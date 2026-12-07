//! Validate the page a person was reading when they wrote to Claude.

use anyhow::{Context, Result};

use super::super::compose::{without_mentions, RoomLine};
use super::super::records::ChatRecord;
use super::Post;
use crate::plan_server::context::PlanContext;
use crate::plan_session::attachments::{resolve, Attachment, AttachmentKind, MAX_ATTACHMENTS};
use crate::plan_session::input::{sanitize, slash_line};

impl Post {
    /// Refuses a message to Claude that is over the delivery budget, and answers the viewed
    /// page stored with it, as JSON.
    pub(super) fn sized_for_claude(
        &mut self,
        ctx: &PlanContext,
        chat: Option<&ChatRecord>,
        line: &RoomLine,
        attachments: &[Attachment],
    ) -> Result<Option<String>> {
        let page = self.page(ctx, chat, line, attachments);
        if page.is_none() {
            self.check_budget(ctx, chat, line, attachments)?;
        }
        page.map(|page| serde_json::to_string(&page))
            .transpose()
            .context("encode the viewed page")
    }

    /// The viewed page this message offers Claude: a whole document, never a passage, since
    /// the room compares its path and text to tell what a session already has. The author did
    /// not attach it, so a page that is refused, does not fit beside the message or would
    /// follow a slash command is left out and the message goes without it.
    fn page(
        &mut self,
        ctx: &PlanContext,
        chat: Option<&ChatRecord>,
        line: &RoomLine,
        attachments: &[Attachment],
    ) -> Option<Attachment> {
        let input = self.viewed.take()?;
        let whole = input.kind == AttachmentKind::Source
            && input.anchor.is_none()
            && input.lines.is_none()
            && input.stage.is_none();
        let slash = slash_line(&sanitize(&without_mentions(&line.text))).is_some();
        if !whole || slash || attachments.len() >= MAX_ATTACHMENTS {
            return None;
        }
        let page = resolve(&ctx.project(), *input).ok()?;
        let mut all = attachments.to_vec();
        all.push(page.clone());
        self.check_budget(ctx, chat, line, &all).ok()?;
        Some(page)
    }
}
