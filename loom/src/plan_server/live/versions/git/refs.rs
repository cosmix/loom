use std::borrow::Cow;
use std::fmt::Write;

use super::*;

fn encode_plan(slug: &str) -> String {
    let mut name = String::new();
    for ch in slug.chars() {
        if !ch.is_ascii()
            || ch.is_ascii_lowercase()
            || ch.is_ascii_digit()
            || matches!(ch, '_' | '-')
        {
            name.push(ch);
        } else {
            write!(&mut name, "={:02x}", ch as u8).unwrap();
        }
    }
    name
}

fn decode_plan(name: &str) -> Result<String> {
    let mut bytes = Vec::new();
    let mut rest = name;
    while let Some((literal, escape)) = rest.split_once('=') {
        bytes.extend_from_slice(literal.as_bytes());
        let hex = escape.get(..2).context("incomplete plan ref escape")?;
        bytes.push(u8::from_str_radix(hex, 16)?);
        rest = &escape[2..];
    }
    bytes.extend_from_slice(rest.as_bytes());
    let slug = String::from_utf8(bytes)?;
    ensure!(encode_plan(&slug) == name, "noncanonical plan ref");
    Ok(slug)
}

pub(in super::super) fn ref_for(root: &Path, scope: &Scope) -> Result<String> {
    let (namespace, component) = match scope {
        Scope::Feature(s) => {
            ensure!(!s.contains('/'), "feature slug must be one ref component");
            ("features", Cow::Borrowed(s.as_str()))
        }
        Scope::Plan(s) => ("plans", Cow::Owned(encode_plan(s))),
    };
    // A loose ref's filename must leave room for the five-byte .lock suffix.
    ensure!(
        component.len() <= 250,
        "version ref component exceeds 250 bytes"
    );
    let name = format!("{REF_ROOT}{namespace}/{component}");
    read(root, &["check-ref-format", &name])?;
    Ok(name)
}

pub(in super::super) fn scope_from_ref(name: &str) -> Result<Option<Scope>> {
    let Some(name) = name.strip_prefix(REF_ROOT) else {
        return Ok(None);
    };
    if let Some(feature) = name.strip_prefix("features/") {
        Ok(Some(Scope::Feature(feature.into())))
    } else if let Some(plan) = name.strip_prefix("plans/") {
        Ok(Some(Scope::Plan(decode_plan(plan)?)))
    } else {
        Ok(None)
    }
}

pub(in super::super) fn keep_scope_tip(root: &Path, scope: &Scope) -> Result<()> {
    let Some(id) = tip(root, &ref_for(root, scope)?)? else {
        // A document can move again before its intermediate scope has a ref.
        return Ok(());
    };
    let name = format!("{REF_ROOT}keep/{}", id.0);
    if let Err(error) = read(root, &["update-ref", "--no-deref", &name, &id.0, ZERO]) {
        if tip(root, &name)?.as_ref() != Some(&id) {
            return Err(error);
        }
    }
    Ok(())
}
