//! Typed field extraction for `~/.loom/config.toml`'s parsed `DocumentMut`.
//!
//! Split out of `mod.rs` to keep that file under Rule 17's 400-line limit —
//! [`super::parse_document_lenient`] is the only caller, walking one `[section]
//! field` pair per registered key. A key whose value fails its type or value
//! check reads as unset and is recorded as a [`ConfigProblem`] naming the key,
//! so one bad key never discards the rest of the file.

use std::cell::RefCell;

use toml_edit::DocumentMut;

/// One user-config key whose value was dropped, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigProblem {
    /// The dotted key, e.g. `pressure.codex_model`.
    pub key: String,
    /// What is wrong with the value, e.g. `"x" is not one of the expected values: a, b`.
    pub message: String,
}

impl std::fmt::Display for ConfigProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.key, self.message)
    }
}

/// A parsed document plus the problems found while reading its keys.
pub(super) struct Doc {
    doc: DocumentMut,
    problems: RefCell<Vec<ConfigProblem>>,
}

impl Doc {
    pub(super) fn new(doc: DocumentMut) -> Self {
        Self {
            doc,
            problems: RefCell::new(Vec::new()),
        }
    }

    pub(super) fn into_problems(self) -> Vec<ConfigProblem> {
        self.problems.into_inner()
    }

    /// Record `message` against `section.field` and read the key as unset.
    fn reject<T>(&self, section: &str, field: &str, message: String) -> Option<T> {
        self.problems.borrow_mut().push(ConfigProblem {
            key: format!("{section}.{field}"),
            message,
        });
        None
    }

    fn mismatch<T>(
        &self,
        section: &str,
        field: &str,
        expected: &str,
        item: &toml_edit::Item,
    ) -> Option<T> {
        let found = item.type_name();
        self.reject(
            section,
            field,
            format!("expected {expected}, found {found}"),
        )
    }
}

fn section_item<'a>(doc: &'a Doc, section: &str, field: &str) -> Option<&'a toml_edit::Item> {
    doc.doc.get(section)?.get(field)
}

pub(super) fn get_bool(doc: &Doc, section: &str, field: &str) -> Option<bool> {
    let item = section_item(doc, section, field)?;
    item.as_bool()
        .or_else(|| doc.mismatch(section, field, "a bool", item))
}

pub(super) fn get_u32(doc: &Doc, section: &str, field: &str) -> Option<u32> {
    let item = section_item(doc, section, field)?;
    let Some(int) = item.as_integer() else {
        return doc.mismatch(section, field, "an integer", item);
    };
    let Ok(number) = u32::try_from(int) else {
        return doc.reject(section, field, format!("{int} is out of range for a u32"));
    };
    let key = format!("{section}.{field}");
    let min = super::keys::number_min(&key);
    if number < min {
        return doc.reject(
            section,
            field,
            format!("{number} is below the minimum of {min}"),
        );
    }
    let max = super::keys::number_max(&key);
    if number > max {
        return doc.reject(
            section,
            field,
            format!("{number} is above the maximum of {max}"),
        );
    }
    Some(number)
}

pub(super) fn get_string(doc: &Doc, section: &str, field: &str) -> Option<String> {
    let item = section_item(doc, section, field)?;
    let Some(text) = item.as_str() else {
        return doc.mismatch(section, field, "a string", item);
    };
    (!text.is_empty()).then(|| text.to_owned())
}

/// Extract and validate an enum-typed field against `allowed`, a
/// `&'static [&'static str]` (see [`super::keys::ValueKind::Enum`]).
pub(super) fn get_enum(doc: &Doc, section: &str, field: &str, allowed: &[&str]) -> Option<String> {
    get_resolved(doc, section, field, allowed, |raw| {
        allowed.contains(&raw).then(|| raw.to_owned())
    })
}

/// [`get_enum`] over [`crate::codex::CODEX_MODELS`], returning the current
/// model a superseded id resolves to (see [`crate::codex::resolve_codex_model`]).
pub(super) fn get_codex_model(doc: &Doc, section: &str, field: &str) -> Option<String> {
    get_resolved(doc, section, field, crate::codex::CODEX_MODELS, |raw| {
        crate::codex::resolve_codex_model(raw).map(str::to_owned)
    })
}

/// Read a string field and map it through `resolve`; a `None` from `resolve`
/// records the "not one of the expected values" problem listing `allowed`.
fn get_resolved(
    doc: &Doc,
    section: &str,
    field: &str,
    allowed: &[&str],
    resolve: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let item = section_item(doc, section, field)?;
    let Some(raw) = item.as_str() else {
        return doc.mismatch(section, field, "a string", item);
    };
    resolve(raw).or_else(|| {
        doc.reject(
            section,
            field,
            format!(
                "{raw:?} is not one of the expected values: {}",
                allowed.join(", ")
            ),
        )
    })
}
