//! Planner settings exposed through `loom config`.

use super::keys::{KeySpec, ValueKind};

const PROVIDERS: &[&str] = &[
    "none",
    "pomerium",
    "entra-app-proxy",
    "authelia",
    "traefik-forward-auth",
    "oauth2-proxy",
];
const IDENTITY_MODES: &[&str] = &["assertion", "headers"];
const WEB_FETCH_MODES: &[&str] = &["ask", "listed", "only", "always", "never"];

macro_rules! plan_key {
    ($field:literal, $kind:expr, $help:literal) => {
        KeySpec {
            name: concat!("plan.", $field),
            section: "plan",
            field: $field,
            kind: $kind,
            help: $help,
        }
    };
}

/// Hosted settings, including the fetch policy and summary switch shared with solo mode.
pub const HOSTED_KEYS: &[KeySpec] = &[
    plan_key!(
        "host",
        ValueKind::String,
        "IP address the hosted planner binds"
    ),
    plan_key!(
        "port",
        ValueKind::Number,
        "Port the hosted planner binds when set"
    ),
    plan_key!(
        "public_url",
        ValueKind::String,
        "Public URL people use to open the hosted planner"
    ),
    plan_key!(
        "provider",
        ValueKind::Enum(PROVIDERS),
        "Sign-in provider for the hosted planner"
    ),
    plan_key!(
        "identity",
        ValueKind::Enum(IDENTITY_MODES),
        "How the provider sends a person's identity"
    ),
    plan_key!(
        "assertion_header",
        ValueKind::String,
        "Header that carries the signed identity assertion"
    ),
    plan_key!(
        "key_source",
        ValueKind::String,
        "HTTPS URL or file: path of the assertion verification keys"
    ),
    plan_key!(
        "id_field",
        ValueKind::String,
        "Identity claim or header for the person's stable ID"
    ),
    plan_key!(
        "name_field",
        ValueKind::String,
        "Identity claim or header for the person's display name"
    ),
    plan_key!(
        "email_field",
        ValueKind::String,
        "Identity claim or header for the person's email"
    ),
    plan_key!(
        "avatar_field",
        ValueKind::String,
        "Identity claim or header for the person's avatar URL"
    ),
    plan_key!(
        "groups_field",
        ValueKind::String,
        "Identity claim or header for the person's groups"
    ),
    plan_key!(
        "trusted_proxies",
        ValueKind::String,
        "Comma-separated trusted proxy IP addresses or CIDR ranges"
    ),
    plan_key!(
        "sign_out_url",
        ValueKind::String,
        "URL the planner opens when a person signs out"
    ),
    plan_key!(
        "repository",
        ValueKind::String,
        "Repository the hosted planner serves (user file only)"
    ),
    plan_key!(
        "runtime_dir",
        ValueKind::String,
        "Directory under which the hosted planner keeps its records"
    ),
    plan_key!(
        "superowners",
        ValueKind::String,
        "Comma-separated stable IDs or emails of hosted planner superowners"
    ),
    plan_key!(
        "version_pause_secs",
        ValueKind::Number,
        "Seconds without edits before a document version is made"
    ),
    plan_key!(
        "inbox_read_days",
        ValueKind::Number,
        "Days a read inbox item remains listed"
    ),
    plan_key!(
        "claude_turns",
        ValueKind::Number,
        "Maximum concurrent Claude turns on the hosted planner"
    ),
    plan_key!(
        "web_fetch_mode",
        ValueKind::Enum(WEB_FETCH_MODES),
        "Planner-wide policy for fetching websites: ask (a card for each fetch), listed (hosts in plan.web_fetch_hosts need no card, others ask), only (hosts in plan.web_fetch_hosts are the only ones allowed), always (any public host name; never a local or single-label name), never (no fetches)"
    ),
    plan_key!(
        "web_fetch_hosts",
        ValueKind::String,
        "Comma-separated hosts used by plan.web_fetch_mode listed (fetched without asking) and only (the only hosts fetched)"
    ),
    plan_key!(
        "summaries_auto",
        ValueKind::Bool,
        "Whether the planner rebuilds summaries automatically"
    ),
];

/// Whether the dashboard omits this setting from its configuration editor.
pub fn is_operator_key(spec: &KeySpec) -> bool {
    HOSTED_KEYS.iter().any(|key| key.name == spec.name)
}
