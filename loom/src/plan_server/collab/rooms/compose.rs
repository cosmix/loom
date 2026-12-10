//! Build room history and addressed messages for the Claude pane.

use std::collections::VecDeque;

use serde_json::json;

use super::address::claude_mentions;
use super::opening::OpeningBudget;
use crate::plan_server::wire::chat::ChatRow;
use crate::plan_session::input::{
    check_alone, check_delivered, sanitize, slash_line, MAX_DELIVERED_BYTES,
};

const OPEN: &str = "```loom-room\n[";
const CLOSE: &str = "]\n```";
const CONTINUING: &str = "This conversation continues after a planner restart. The block below contains the room's earlier messages and Claude's final replies.\n\n";
const CONTINUING_PAUSED: &str = "This conversation continues after a pause. The block below contains the room's earlier messages and Claude's final replies.\n\n";

#[derive(Debug, PartialEq, Eq)]
pub struct RoomLine {
    pub from: String,
    pub to_claude: bool,
    pub text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Delivery {
    Slash(String),
    Block(String),
    /// Also used for a slash message with attachments.
    TooLong,
}

pub fn conversation_block(lines: &[RoomLine], addressed: &RoomLine, cap_bytes: usize) -> String {
    room_block(
        lines.iter().map(encode_line),
        lines.len(),
        Some(encode_line(addressed)),
        cap_bytes,
    )
}

/// The addressed line must survive truncation, even when the omission marker cannot fit.
pub struct ContinuationBudget<'a> {
    pub addressed: Option<&'a RoomLine>,
    pub cap_bytes: usize,
    pub paused: bool,
}

impl From<&ChatRow> for ContinuationBudget<'_> {
    fn from(_: &ChatRow) -> Self {
        Self {
            addressed: None,
            cap_bytes: MAX_DELIVERED_BYTES,
            paused: false,
        }
    }
}

/// A chat row requests a history-only opening. At handoff the caller supplies the
/// addressed line and the bytes left after reserving the offer and attachments.
pub fn continuation<'a>(
    budget: impl Into<ContinuationBudget<'a>>,
    lines: &[RoomLine],
    finals: &[String],
) -> String {
    let budget = budget.into();
    let history = lines
        .iter()
        .map(encode_line)
        .chain(finals.iter().map(|text| encode("Claude", false, text)));
    let opening = if budget.paused {
        CONTINUING_PAUSED
    } else {
        CONTINUING
    };
    let block = room_block(
        history,
        lines.len() + finals.len(),
        budget.addressed.map(encode_line),
        budget.cap_bytes.saturating_sub(opening.len()),
    );
    format!("{opening}{block}")
}

/// The attachment block is supplied without the blank line that separates it from the room block.
pub fn delivery(lines: &[RoomLine], addressed: &RoomLine, attachments: &str) -> Delivery {
    OpeningBudget::default().delivery(lines, addressed, attachments)
}

impl OpeningBudget {
    pub(super) fn delivery(
        &self,
        lines: &[RoomLine],
        addressed: &RoomLine,
        attachments: &str,
    ) -> Delivery {
        let available = MAX_DELIVERED_BYTES.saturating_sub(self.offer_bytes);
        let text = sanitize(&without_mentions(&addressed.text));
        if slash_line(&text).is_some() {
            let command = text.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            let command = command.trim_end();
            return if check_alone(command, usize::from(!attachments.is_empty())).is_ok()
                && command.len() <= available
                && check_delivered(command).is_ok()
            {
                Delivery::Slash(command.to_owned())
            } else {
                Delivery::TooLong
            };
        }
        // format_message adds two newlines before the attachment block. No room block line can
        // match an attachment tag because each JSON string occupies part of the array's single line.
        let separator = if attachments.is_empty() { "" } else { "\n\n" };
        let cap = available.saturating_sub(attachments.len() + separator.len());
        let block = if self.continuing {
            let budget = ContinuationBudget {
                addressed: Some(addressed),
                cap_bytes: cap,
                paused: self.paused,
            };
            continuation(budget, lines, &[])
        } else {
            conversation_block(lines, addressed, cap)
        };
        if block.len() > cap {
            Delivery::TooLong
        } else {
            Delivery::Block(block)
        }
    }
}

pub(super) fn without_mentions(text: &str) -> String {
    let mut result = String::new();
    let mut start = 0;
    for mention in claude_mentions(text) {
        result.push_str(&text[start..mention.start]);
        start = mention.end;
    }
    result.push_str(&text[start..]);
    result
}

fn encode_line(line: &RoomLine) -> String {
    encode(&line.from, line.to_claude, &line.text)
}

fn encode(from: &str, to_claude: bool, text: &str) -> String {
    let json = json!({ "from": from, "to_claude": to_claude, "text": text }).to_string();
    // JSON leaves DEL and C1 controls literal. Escape them before the pane strips controls.
    if !json.chars().any(char::is_control) {
        return json;
    }
    let mut escaped = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_control() {
            escaped.push_str(&format!("\\u{:04x}", u32::from(c)));
        } else {
            escaped.push(c);
        }
    }
    escaped
}

fn room_block(
    history: impl DoubleEndedIterator<Item = String>,
    history_len: usize,
    addressed: Option<String>,
    cap: usize,
) -> String {
    let mut entries = VecDeque::new();
    let mut remaining = cap.saturating_sub(OPEN.len() + CLOSE.len());
    let reserve = usize::from(addressed.is_some());
    if let Some(addressed) = addressed {
        remaining = remaining.saturating_sub(addressed.len());
        entries.push_back(addressed);
    }
    for line in history.rev() {
        let cost = line.len() + usize::from(!entries.is_empty());
        if cost > remaining {
            break;
        }
        remaining -= cost;
        entries.push_front(line);
    }
    let mut omitted = history_len + reserve - entries.len();
    while omitted > 0 {
        let marker = format!(r#"{{"omitted":{omitted}}}"#);
        if marker.len() + usize::from(!entries.is_empty()) <= remaining {
            entries.push_front(marker);
            break;
        }
        // The addressed line can use the entire budget when the marker cannot fit beside it.
        if entries.len() == reserve {
            break;
        }
        if let Some(oldest) = entries.pop_front() {
            remaining += oldest.len() + usize::from(!entries.is_empty());
            omitted += 1;
        }
    }
    let body = entries.make_contiguous().join(",");
    format!("{OPEN}{body}{CLOSE}")
}
