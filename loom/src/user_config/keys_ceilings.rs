//! Registry rows for native subagents and run ceilings.

use super::keys::{KeySpec, ValueKind};

pub(super) const NATIVE_KEYS: &[KeySpec] = &[
    KeySpec {
        name: "native.codex_subagents",
        section: "native",
        field: "codex_subagents",
        kind: ValueKind::Bool,
        help: "Let Codex workers start subagents once a probe of the installed Codex passed",
    },
    KeySpec {
        name: "native.agy_subagents",
        section: "native",
        field: "agy_subagents",
        kind: ValueKind::Bool,
        help: "Let agy workers start subagents once a probe of the installed agy passed",
    },
];

pub(super) const CEILINGS_KEYS: &[KeySpec] = &[
    KeySpec {
        name: "ceilings.max_parallel",
        section: "ceilings",
        field: "max_parallel",
        kind: ValueKind::Number,
        help: "Maximum concurrent stage sessions per run (default 6). Override with loom run -p N",
    },
    KeySpec {
        name: "ceilings.claude_workers",
        section: "ceilings",
        field: "claude_workers",
        kind: ValueKind::Number,
        help: "Maximum concurrent Claude workers per daemon (0 means no ceiling)",
    },
    KeySpec {
        name: "ceilings.codex_workers",
        section: "ceilings",
        field: "codex_workers",
        kind: ValueKind::Number,
        help: "Maximum concurrent Codex workers per daemon (0 means no ceiling)",
    },
    KeySpec {
        name: "ceilings.agy_workers",
        section: "ceilings",
        field: "agy_workers",
        kind: ValueKind::Number,
        help: "Maximum concurrent agy workers per daemon (0 means no ceiling)",
    },
    KeySpec {
        name: "ceilings.shift_percent",
        section: "ceilings",
        field: "shift_percent",
        kind: ValueKind::Number,
        help: "Quota usage percent above which new eligible workers shift providers (1 to 100, default 75)",
    },
    KeySpec {
        name: "ceilings.check_commands",
        section: "ceilings",
        field: "check_commands",
        kind: ValueKind::Number,
        help: "How many project commands loom runs at once (1 to 256; default 4)",
    },
];
