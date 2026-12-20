//! The capped text one prompt wrote, and the report taken from it.

use crate::native_worker::model::MAX_FRAME_BYTES;

/// Most bytes one text buffer keeps: the frame limit. With at most
/// `MAX_PROMPTS_IN_FLIGHT` slots of two buffers each plus one held answer
/// (five `PromptText`s, about 10 MiB), that is the most ever retained, and a
/// report stays far below the store's record limit.
pub const MAX_ACP_TEXT_BYTES: usize = MAX_FRAME_BYTES;

/// Text a buffer keeps up to `MAX_ACP_TEXT_BYTES`; later text is dropped and
/// marks the buffer truncated.
#[derive(Debug, Default, Clone)]
struct TextBuffer {
    text: String,
    truncated: bool,
}

impl TextBuffer {
    fn push(&mut self, chunk: &str) {
        if self.truncated {
            return;
        }
        let room = MAX_ACP_TEXT_BYTES - self.text.len();
        if chunk.len() <= room {
            self.text.push_str(chunk);
            return;
        }
        self.text
            .push_str(&chunk[..chunk.floor_char_boundary(room)]);
        self.truncated = true;
    }

    fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }
}

/// The text of one prompt: all of it, and what followed its last tool call.
#[derive(Debug, Default, Clone)]
pub(super) struct PromptText {
    all: TextBuffer,
    after_tool: TextBuffer,
}

/// A report and whether it is whole (`false` when a buffer was truncated).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Report {
    pub text: String,
    pub complete: bool,
}

impl PromptText {
    pub(super) fn push(&mut self, chunk: &str) {
        self.all.push(chunk);
        self.after_tool.push(chunk);
    }

    pub(super) fn tool_started(&mut self) {
        self.after_tool = TextBuffer::default();
    }

    /// The after-tool text when it is not blank, else all the text; `None`
    /// when both are blank. A truncated buffer gets the marker line and is
    /// incomplete.
    pub(super) fn report(&self) -> Option<Report> {
        let chosen = if self.after_tool.is_blank() {
            &self.all
        } else {
            &self.after_tool
        };
        if chosen.is_blank() {
            return None;
        }
        if chosen.truncated {
            return Some(Report {
                text: format!(
                    "{}\n\n[report truncated: loom kept the first {MAX_ACP_TEXT_BYTES} bytes]",
                    chosen.text
                ),
                complete: false,
            });
        }
        Some(Report {
            text: chosen.text.clone(),
            complete: true,
        })
    }

    /// The larger of the two buffers' sizes.
    #[cfg(test)]
    pub(super) fn retained_bytes(&self) -> usize {
        self.all.text.len().max(self.after_tool.text.len())
    }
}
