//! The provider log of a probe run made shareable: ids, paths and the user's name
//! are replaced, everything else keeps its form (NS4: the capture is the input of
//! the fix when the gate fails).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde_json::{Map, Value};

const UNPARSED_LINE: &str = r#"{"loom":"unparsed line"}"#;
const PATH: &str = "<path>";
const USER: &str = "<user>";
const EMAIL: &str = "<email>";
/// What a replacement puts in: no later replacement may cut into it.
const PLACEHOLDERS: &str = r"<id-\d+>|<email>|<path>|<user>";
/// A name shorter than this is replaced only as a whole word: replacing a name like
/// `me` anywhere would cut up the protocol's own words.
const MIN_FREE_NAME_BYTES: usize = 4;
/// A collected id shorter than this is replaced only as the value that names it, and
/// one shorter than [`MIN_FREE_ID_BYTES`] only as a whole word elsewhere.
const MIN_REPEATED_ID_BYTES: usize = 3;
const MIN_FREE_ID_BYTES: usize = 6;
/// The one map both protocols key by id (Codex, by thread id).
const ID_KEYED: &str = "agentsStates";

/// A UUID, or loom's own invocation id.
static IDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"inv-[0-9a-f]{32}|[0-9a-fA-F]{8}-(?:[0-9a-fA-F]{4}-){3}[0-9a-fA-F]{12}")
        .expect("valid regex")
});

/// The `@` may be percent-encoded, as in a URL.
static EMAILS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[A-Za-z0-9._%+-]+(?:@|%40)[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+").expect("valid regex")
});

/// A quoted path, which may hold spaces.
static QUOTED_PATHS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#""(?:~/|/)[^"\n]*/[^"\n]*"|'(?:~/|/)[^'\n]*/[^'\n]*'"#).expect("valid regex")
});

/// `~/..`, or a `/` followed by at least two segments. A segment runs to white space, a
/// quote, `<`, `>` or `|`; an escaped space, a quote inside a word and the placeholders
/// put in before belong to it. A following word that holds a `/` is taken as the rest
/// of a path with a space. A `/` may be percent-encoded, as in a URL.
static PATHS: LazyLock<Regex> = LazyLock::new(|| {
    let part = r#"(?:<id-\d+>|<user>|<email>|\\ |["'][A-Za-z0-9_]|[^\s/"'`<>|])"#;
    let sep = "(?:/|%2[Ff])";
    let spaced = format!(r"(?: {part}+(?:{sep}+{part}*)+)*");
    let home = format!(r"~{sep}(?:{part}|/)*{spaced}");
    let root = format!(r"{sep}+{part}+(?:{sep}+{part}+)+{sep}*{spaced}");
    Regex::new(&format!("{home}|{root}")).expect("valid regex")
});

/// A protocol method name such as `item/agentMessage/delta`: no path, though it
/// holds what the path rule would take.
static METHOD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_]+(?:/[A-Za-z_]+)*$").expect("valid regex"));

/// The provider log of a probe run made shareable: a string value that is a path and
/// every path within a string become `<path>`; every id (a UUID or an invocation id
/// anywhere, the value of any key that names ids, the keys of `agentsStates`) becomes
/// `<id-N>` wherever it stands, the same value the same N; e-mail addresses become
/// `<email>` and the user's name `<user>`; numbers, booleans, `null` and absent keys
/// are kept as they are.
pub fn scrub_capture(log: &str) -> String {
    Scrubber::new(user_names()).capture(log)
}

/// [`scrub_capture`]'s text pass, for a reason that goes into a record or a surface.
pub(crate) fn scrub_text(text: &str) -> String {
    Scrubber::new(user_names()).text(text)
}

/// The name of the home directory and the login name.
fn user_names() -> Vec<String> {
    let home = std::env::var("HOME").ok();
    let home = home.as_deref().and_then(|home| Path::new(home).file_name());
    home.and_then(|name| name.to_str().map(str::to_owned))
        .into_iter()
        .chain(std::env::var("USER").ok())
        .collect()
}

pub(super) struct Scrubber {
    user: Option<Regex>,
    ids: HashMap<String, usize>,
    /// Every id the capture collected that is looked for inside other strings.
    repeated: Option<Regex>,
}

impl Scrubber {
    pub(super) fn new(mut names: Vec<String>) -> Self {
        names.retain(|name| !name.is_empty());
        // The longest first: one name may hold the other.
        names.sort_by_key(|name| std::cmp::Reverse(name.len()));
        Self {
            user: skipping_placeholders(name_patterns(&names)),
            ids: HashMap::new(),
            repeated: None,
        }
    }

    pub(super) fn capture(&mut self, log: &str) -> String {
        let frames: Vec<Option<Value>> = log
            .lines()
            .map(|line| serde_json::from_str(line).ok())
            .collect();
        // All ids first: a frame may repeat one that only a later frame names.
        let mut ids = BTreeSet::new();
        for frame in frames.iter().flatten() {
            collect_ids(frame, &mut ids);
        }
        self.repeated = repeated_ids(ids);
        let mut out = String::with_capacity(log.len());
        for frame in frames {
            match frame {
                Some(frame) => out.push_str(&self.value(frame).to_string()),
                None => out.push_str(UNPARSED_LINE),
            }
            out.push('\n');
        }
        out
    }

    fn value(&mut self, value: Value) -> Value {
        match value {
            Value::String(text) if is_path(&text) => Value::String(PATH.to_owned()),
            Value::String(text) => Value::String(self.text(&text)),
            Value::Array(items) => items.into_iter().map(|item| self.value(item)).collect(),
            Value::Object(fields) => Value::Object(self.object(fields)),
            other => other,
        }
    }

    fn object(&mut self, fields: Map<String, Value>) -> Map<String, Value> {
        let mut out = Map::new();
        for (key, value) in fields {
            let value = match value {
                Value::String(name) if key == "method" && METHOD.is_match(&name) => {
                    Value::String(name)
                }
                value if names_ids(&key) => self.ids_in(value),
                Value::Object(states) if key == ID_KEYED => Value::Object(self.id_keys(states)),
                value => self.value(value),
            };
            insert_unique(&mut out, self.key(&key), value);
        }
        out
    }

    /// A map keyed by ids: each key is one, whatever its form.
    fn id_keys(&mut self, fields: Map<String, Value>) -> Map<String, Value> {
        let mut out = Map::new();
        for (key, value) in fields {
            let id = self.id(&key);
            insert_unique(&mut out, id, self.value(value));
        }
        out
    }

    /// The value of a key that names ids: a string, or an array of strings.
    fn ids_in(&mut self, value: Value) -> Value {
        match value {
            Value::String(id) => Value::String(self.id(&id)),
            Value::Array(items) => items
                .into_iter()
                .map(|item| match item {
                    Value::String(id) => Value::String(self.id(&id)),
                    other => self.value(other),
                })
                .collect(),
            other => self.value(other),
        }
    }

    /// A map may be keyed by path or by id. Every other key is the protocol's own and
    /// is kept, also one that holds the user's name.
    fn key(&mut self, key: &str) -> String {
        if is_path(key) {
            return PATH.to_owned();
        }
        let whole = key.len() >= MIN_FREE_ID_BYTES
            && self.repeated.as_ref().is_some_and(|ids| {
                let found = ids.find(key);
                found.is_some_and(|found| found.range() == (0..key.len()))
            });
        if whole {
            return self.id(key);
        }
        let key = EMAILS.replace_all(key, EMAIL);
        let key = self.matched_ids(&IDS, &key);
        PATHS.replace_all(&key, PATH).into_owned()
    }

    fn text(&mut self, text: &str) -> String {
        let text = EMAILS.replace_all(text, EMAIL);
        let mut text = QUOTED_PATHS
            .replace_all(&text, |found: &Captures<'_>| {
                let quote = &found[0][..1];
                format!("{quote}{PATH}{quote}")
            })
            .into_owned();
        if let Some(repeated) = self.repeated.clone() {
            text = self.matched_ids(&repeated, &text);
        }
        let text = self.matched_ids(&IDS, &text);
        let named = match &self.user {
            Some(user) => user
                .replace_all(&text, |found: &Captures<'_>| {
                    let escape = found.name("escape").map_or("", |escape| escape.as_str());
                    placeholder_or(&found[0], || format!("{escape}{USER}"))
                })
                .into_owned(),
            None => text,
        };
        PATHS.replace_all(&named, PATH).into_owned()
    }

    fn matched_ids(&mut self, ids: &Regex, text: &str) -> String {
        ids.replace_all(text, |found: &Captures<'_>| {
            placeholder_or(&found[0], || self.id(&found[0]))
        })
        .into_owned()
    }

    fn id(&mut self, original: &str) -> String {
        let next = self.ids.len() + 1;
        let n = *self.ids.entry(original.to_owned()).or_insert(next);
        format!("<id-{n}>")
    }
}

/// The patterns of the user's names, `names` sorted longest first. A short name is a
/// whole word; an escaped `/` or `@` before it ends in a word character, so it bounds
/// the word too, and is captured to be kept.
fn name_patterns(names: &[String]) -> Vec<String> {
    let (long, short): (Vec<&String>, Vec<&String>) = names
        .iter()
        .partition(|name| name.len() >= MIN_FREE_NAME_BYTES);
    let mut patterns: Vec<String> = long.iter().map(|name| regex::escape(name)).collect();
    if !short.is_empty() {
        let short: Vec<String> = short.iter().map(|name| regex::escape(name)).collect();
        let short = short.join("|");
        patterns.push(format!(r"(?:\b|(?P<escape>%2[Ff]|%40))(?:{short})\b"));
    }
    patterns
}

fn names_ids(key: &str) -> bool {
    key == "id"
        || ["Id", "Ids", "ID", "IDs", "_id", "_ids"]
            .iter()
            .any(|end| key.ends_with(end))
}

/// A string that is one path, spaces and all.
fn is_path(value: &str) -> bool {
    !value.contains('\n')
        && ((value.len() > 1 && value.starts_with('/'))
            || value.starts_with("~/")
            || value.starts_with("file://"))
}

/// `found` unchanged when it is a placeholder, else its replacement.
fn placeholder_or(found: &str, replacement: impl FnOnce() -> String) -> String {
    if found.starts_with('<') && found.ends_with('>') {
        found.to_owned()
    } else {
        replacement()
    }
}

/// `words` as one pattern that matches a placeholder before any of them.
fn skipping_placeholders(words: Vec<String>) -> Option<Regex> {
    (!words.is_empty()).then(|| {
        let pattern = format!("{PLACEHOLDERS}|{}", words.join("|"));
        Regex::new(&pattern).expect("escaped words form a valid regex")
    })
}

fn repeated_ids(ids: BTreeSet<String>) -> Option<Regex> {
    let mut ids: Vec<String> = ids
        .into_iter()
        .filter(|id| id.len() >= MIN_REPEATED_ID_BYTES)
        .collect();
    // The longest first: one id may hold another.
    ids.sort_by_key(|id| std::cmp::Reverse(id.len()));
    let words = ids.iter().map(|id| {
        let edge = |found: Option<char>| {
            let word = found.is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
            if word && id.len() < MIN_FREE_ID_BYTES {
                r"\b"
            } else {
                ""
            }
        };
        let (start, end) = (edge(id.chars().next()), edge(id.chars().next_back()));
        format!("{start}{}{end}", regex::escape(id))
    });
    skipping_placeholders(words.collect())
}

fn collect_ids(value: &Value, ids: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                collect_field(key, value, ids);
                collect_ids(value, ids);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_ids(item, ids);
            }
        }
        _ => {}
    }
}

/// The ids one field names.
fn collect_field(key: &str, value: &Value, ids: &mut BTreeSet<String>) {
    match value {
        Value::String(id) if names_ids(key) => {
            ids.insert(id.clone());
        }
        Value::Array(items) if names_ids(key) => {
            let named = items.iter().filter_map(|item| item.as_str());
            ids.extend(named.map(str::to_owned));
        }
        Value::Object(states) if key == ID_KEYED => ids.extend(states.keys().cloned()),
        _ => {}
    }
}

fn insert_unique(out: &mut Map<String, Value>, key: String, value: Value) {
    let mut unique = key.clone();
    // Two paths scrub to one key; neither entry may drop the other.
    let mut n = 2;
    while out.contains_key(&unique) {
        unique = format!("{key}#{n}");
        n += 1;
    }
    out.insert(unique, value);
}
