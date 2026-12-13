//! Typed field extraction for `~/.loom/config.toml`'s parsed `DocumentMut`.
//!
//! Split out of `mod.rs` to keep that file under Rule 17's 400-line limit —
//! [`super::parse_document`] is the only caller, walking one `[section]
//! field` pair per registered key and converting a type mismatch into an
//! error naming the key, the offending TOML type, and — for `get_u32` — the
//! offending value.

use anyhow::Result;
use toml_edit::DocumentMut;

pub(super) fn section_item<'a>(
    doc: &'a DocumentMut,
    section: &str,
    field: &str,
) -> Option<&'a toml_edit::Item> {
    doc.get(section)?.get(field)
}

pub(super) fn get_bool(doc: &DocumentMut, section: &str, field: &str) -> Result<Option<bool>> {
    match section_item(doc, section, field) {
        None => Ok(None),
        Some(item) => item.as_bool().map(Some).ok_or_else(|| {
            anyhow::anyhow!(
                "{section}.{field}: expected a bool, found {}",
                item.type_name()
            )
        }),
    }
}

pub(super) fn get_u32(doc: &DocumentMut, section: &str, field: &str) -> Result<Option<u32>> {
    match section_item(doc, section, field) {
        None => Ok(None),
        Some(item) => {
            let int = item.as_integer().ok_or_else(|| {
                anyhow::anyhow!(
                    "{section}.{field}: expected an integer, found {}",
                    item.type_name()
                )
            })?;
            let number = u32::try_from(int).map_err(|_| {
                anyhow::anyhow!("{section}.{field}: {int} is out of range for a u32")
            })?;
            let name = format!("{section}.{field}");
            let min = super::keys::number_min(&name);
            if number < min {
                anyhow::bail!("{name}: {number} is below the minimum of {min}");
            }
            Ok(Some(number))
        }
    }
}

pub(super) fn get_string(doc: &DocumentMut, section: &str, field: &str) -> Result<Option<String>> {
    let Some(item) = section_item(doc, section, field) else {
        return Ok(None);
    };
    let text = item.as_str().ok_or_else(|| {
        anyhow::anyhow!(
            "{section}.{field}: expected a string, found {}",
            item.type_name()
        )
    })?;
    Ok((!text.is_empty()).then(|| text.to_owned()))
}

/// Extract and validate an enum-typed field against `allowed`, a
/// `&'static [&'static str]` (see [`super::keys::ValueKind::Enum`]).
pub(super) fn get_enum(
    doc: &DocumentMut,
    section: &str,
    field: &str,
    allowed: &[&str],
) -> Result<Option<String>> {
    get_resolved(doc, section, field, allowed, |raw| {
        allowed.contains(&raw).then(|| raw.to_owned())
    })
}

/// [`get_enum`] over [`crate::codex::CODEX_MODELS`], returning the current
/// model a superseded id resolves to (see [`crate::codex::resolve_codex_model`]).
pub(super) fn get_codex_model(
    doc: &DocumentMut,
    section: &str,
    field: &str,
) -> Result<Option<String>> {
    get_resolved(doc, section, field, crate::codex::CODEX_MODELS, |raw| {
        crate::codex::resolve_codex_model(raw).map(str::to_owned)
    })
}

/// Read a string field and map it through `resolve`; a `None` from `resolve`
/// is the "not one of the expected values" error listing `allowed`.
fn get_resolved(
    doc: &DocumentMut,
    section: &str,
    field: &str,
    allowed: &[&str],
    resolve: impl Fn(&str) -> Option<String>,
) -> Result<Option<String>> {
    let Some(item) = section_item(doc, section, field) else {
        return Ok(None);
    };
    let raw = item.as_str().ok_or_else(|| {
        anyhow::anyhow!(
            "{section}.{field}: expected a string, found {}",
            item.type_name()
        )
    })?;
    match resolve(raw) {
        Some(value) => Ok(Some(value)),
        None => Err(anyhow::anyhow!(
            "{section}.{field}: {raw:?} is not one of the expected values: {}",
            allowed.join(", ")
        )),
    }
}
