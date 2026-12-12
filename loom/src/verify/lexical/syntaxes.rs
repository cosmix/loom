//! Comment and literal rules per language and config format, and the lookup by id or path.

use std::ffi::OsStr;
use std::path::Path;

use super::literals::{Guard, LiteralRule};
use super::{BlockRule, RegexStyle, Syntax};
use crate::language::registry::by_extension;

const SLASH: &[&str] = &["//"];
const HASH: &[&str] = &["#"];

const C_BLOCK: &[BlockRule] = &[BlockRule {
    open: "/*",
    close: "*/",
    nested: false,
    line_start: false,
}];
const NESTED_BLOCK: &[BlockRule] = &[BlockRule {
    open: "/*",
    close: "*/",
    nested: true,
    line_start: false,
}];

const fn esc(open: &'static str, multi_line: bool) -> LiteralRule {
    LiteralRule::escaped(open, multi_line)
}

const fn raw(open: &'static str, multi_line: bool) -> LiteralRule {
    LiteralRule::verbatim(open, multi_line)
}

/// A multi-line quote of a language with `?'` character literals.
const fn char_aware(open: &'static str, guard: Guard) -> LiteralRule {
    esc(open, ML).guarded(guard)
}

const ML: bool = true;
const SL: bool = false;

const fn syntax(
    id: &'static str,
    line_comments: &'static [&'static str],
    block_comments: &'static [BlockRule],
    literals: &'static [LiteralRule],
) -> Syntax {
    Syntax {
        id,
        line_comments,
        block_comments,
        literals,
        regex_literals: None,
        hash_bracket_is_code: false,
        comment_needs_space_before: false,
        quote_needs_boundary: false,
    }
}

const C_LITERALS: &[LiteralRule] = &[esc("\"", SL), esc("'", SL).guarded(Guard::DigitSeparator)];
const CSS_LITERALS: &[LiteralRule] = &[esc("\"", SL), esc("'", SL)];
const HASH_LITERALS: &[LiteralRule] = &[esc("\"", ML), raw("'", ML)];

// Not supported: heredocs (Ruby, PHP, shell), Swift `#"` raw strings, C++ `R"d(` raw strings,
// JavaScript template-literal interpolation nesting, JSX text (a `/*` or a quote in it is
// read as code), Ruby `%q()` and Elixir sigils. Heuristic misreads: Ruby `puts ?'`,
// `a /b + c/d` and an unspaced ternary before a backtick, and a quote after a word character
// in the hash syntax. Add a rule here when a report names one of them.
static SYNTAXES: &[Syntax] = &[
    syntax(
        "rust",
        SLASH,
        NESTED_BLOCK,
        &[
            raw("r", ML).closed_by("\"").guarded(Guard::RustRaw),
            esc("\"", ML),
            esc("'", SL).guarded(Guard::CharLiteral),
        ],
    ),
    syntax(
        "go",
        SLASH,
        C_BLOCK,
        &[raw("`", ML), esc("\"", SL), esc("'", SL)],
    ),
    syntax(
        "python",
        HASH,
        &[],
        &[
            esc("\"\"\"", ML),
            esc("'''", ML),
            esc("\"", SL),
            esc("'", SL),
        ],
    ),
    Syntax {
        regex_literals: Some(RegexStyle::JavaScript),
        ..syntax(
            "javascript",
            SLASH,
            C_BLOCK,
            &[esc("`", ML), esc("\"", SL), esc("'", SL)],
        )
    },
    syntax(
        "java",
        SLASH,
        C_BLOCK,
        &[esc("\"\"\"", ML), esc("\"", SL), esc("'", SL)],
    ),
    syntax(
        "kotlin",
        SLASH,
        NESTED_BLOCK,
        &[raw("\"\"\"", ML), esc("\"", SL), esc("'", SL)],
    ),
    syntax(
        "scala",
        SLASH,
        NESTED_BLOCK,
        &[
            raw("\"\"\"", ML),
            esc("\"", SL),
            esc("'", SL).guarded(Guard::CharLiteral),
        ],
    ),
    syntax(
        "csharp",
        SLASH,
        C_BLOCK,
        &[
            raw("\"\"\"", ML),
            raw("@\"", ML).closed_by("\""),
            raw("@$\"", ML).closed_by("\""),
            esc("\"", SL),
            esc("'", SL),
        ],
    ),
    Syntax {
        regex_literals: Some(RegexStyle::Ruby),
        ..syntax(
            "ruby",
            HASH,
            &[BlockRule {
                open: "=begin",
                close: "=end",
                nested: false,
                line_start: true,
            }],
            &[
                char_aware("\"", Guard::RubyChar),
                char_aware("'", Guard::RubyChar),
                char_aware("`", Guard::RubyChar),
            ],
        )
    },
    Syntax {
        hash_bracket_is_code: true,
        ..syntax(
            "php",
            &["//", "#"],
            C_BLOCK,
            &[esc("\"", ML), esc("'", ML), esc("`", ML)],
        )
    },
    syntax(
        "swift",
        SLASH,
        NESTED_BLOCK,
        &[esc("\"\"\"", ML), esc("\"", SL)],
    ),
    syntax(
        "elixir",
        HASH,
        &[],
        &[
            esc("\"\"\"", ML),
            esc("'''", ML),
            char_aware("\"", Guard::ElixirChar),
            char_aware("'", Guard::ElixirChar),
        ],
    ),
    syntax("c", SLASH, C_BLOCK, C_LITERALS),
    syntax("cpp", SLASH, C_BLOCK, C_LITERALS),
    syntax(
        "dart",
        SLASH,
        NESTED_BLOCK,
        &[
            esc("'''", ML),
            esc("\"\"\"", ML),
            esc("\"", SL),
            esc("'", SL),
        ],
    ),
    Syntax {
        comment_needs_space_before: true,
        quote_needs_boundary: true,
        ..syntax("hash", HASH, &[], HASH_LITERALS)
    },
    // A quote outside a TOML comment always opens a string, so it needs no boundary.
    Syntax {
        comment_needs_space_before: true,
        ..syntax(
            "toml",
            HASH,
            &[],
            &[
                esc("\"\"\"", ML),
                raw("'''", ML),
                esc("\"", ML),
                raw("'", ML),
            ],
        )
    },
    syntax("css", &[], C_BLOCK, CSS_LITERALS),
    syntax("scss", SLASH, C_BLOCK, CSS_LITERALS),
    syntax(
        "markup",
        &[],
        &[BlockRule {
            open: "<!--",
            close: "-->",
            nested: false,
            line_start: false,
        }],
        &[],
    ),
    syntax("sql", &["--"], C_BLOCK, &[raw("'", ML), raw("\"", SL)]),
];

/// Config formats with no registry language, by extension (matched ignoring ASCII case).
const CONFIG_EXTENSIONS: &[(&str, &[&str])] = &[
    ("hash", &["sh", "bash", "zsh", "yaml", "yml", "mk"]),
    ("toml", &["toml"]),
    ("css", &["css"]),
    ("scss", &["scss", "less"]),
    (
        "markup",
        &["html", "htm", "xhtml", "xml", "svg", "vue", "svelte"],
    ),
    ("sql", &["sql"]),
];

/// Exact file names (matched case-sensitively) whose format has no extension.
const FILE_NAMES: &[(&str, &str)] = &[
    ("Dockerfile", "hash"),
    ("Makefile", "hash"),
    ("GNUmakefile", "hash"),
];

impl Syntax {
    /// The syntax for a registry language id or a config id; `typescript` maps to `javascript`.
    pub(crate) fn for_id(id: &str) -> Option<&'static Syntax> {
        let id = if id == "typescript" { "javascript" } else { id };
        SYNTAXES.iter().find(|syntax| syntax.id == id)
    }

    /// The syntax for a file: registry extension first, then config extension, then exact file
    /// name. `None` means the file type has no scanner.
    pub(crate) fn for_path(path: &Path) -> Option<&'static Syntax> {
        if let Some(extension) = path.extension().and_then(OsStr::to_str) {
            if let Some(spec) = by_extension(extension) {
                return Self::for_id(spec.id);
            }
            let config = CONFIG_EXTENSIONS.iter().find(|(_, extensions)| {
                extensions
                    .iter()
                    .any(|candidate| candidate.eq_ignore_ascii_case(extension))
            });
            if let Some((id, _)) = config {
                return Self::for_id(id);
            }
        }
        let name = path.file_name().and_then(OsStr::to_str)?;
        let (_, id) = FILE_NAMES
            .iter()
            .find(|(candidate, _)| *candidate == name)?;
        Self::for_id(id)
    }
}
