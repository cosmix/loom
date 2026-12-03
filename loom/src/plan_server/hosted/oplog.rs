//! JSON lines for the hosted planner's operator log.

use std::io::{self, Write};

use chrono::{SecondsFormat, Utc};
use serde::Serialize;

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum OpEvent {
    Start {
        version: String,
        listen: String,
        public_url: Option<String>,
        provider: String,
        records_reset: Vec<String>,
        records_backup: Option<String>,
    },
    Warning {
        message: String,
    },
    Ready,
    Refused {
        status: u16,
        reason: String,
        route: String,
        person: Option<String>,
    },
    Stopping,
    Stopped,
    Note {
        message: String,
    },
}

#[derive(Serialize)]
struct Entry<'a> {
    ts: String,
    #[serde(flatten)]
    event: &'a OpEvent,
}

pub fn emit(event: &OpEvent) {
    let entry = Entry {
        ts: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        event,
    };
    if let Ok(line) = serde_json::to_string(&entry) {
        let mut stdout = io::stdout().lock();
        let _ = writeln!(stdout, "{line}");
        let _ = stdout.flush();
    }
}
