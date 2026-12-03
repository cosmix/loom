use crate::commands::usage::transcript::Request;
use crate::provider_data::claude::ClaudeUsage;

pub(crate) fn request(model: &str, resident_input: u64) -> Request {
    Request {
        message_id: None,
        timestamp: chrono::Utc::now(),
        model: model.to_owned(),
        usage: ClaudeUsage {
            input: resident_input,
            ..ClaudeUsage::default()
        },
        tool_uses: Vec::new(),
        thinking_chars: 0,
        text_chars: 0,
        normalization: Default::default(),
    }
}
