//! Lookup helpers for the web bundle embedded by `build.rs`.

/// A binary asset addressed relative to `web/dist`.
pub type WebAsset = (&'static str, &'static [u8]);

include!(concat!(env!("OUT_DIR"), "/web_assets.rs"));

/// Return an embedded request path and its MIME type.
pub fn lookup(path: &str) -> Option<(&'static [u8], &'static str)> {
    let key = path.strip_prefix('/').unwrap_or(path);
    let key = if key.is_empty() { "index.html" } else { key };
    WEB_ASSETS
        .iter()
        .find(|(asset_key, _)| *asset_key == key)
        .map(|(key, bytes)| (*bytes, mime_for(key)))
}

/// Return the embedded asset stored under exactly `name` (a key relative to
/// `web/dist`, such as `"index.html"`), if the bundle carries it.
pub fn page(name: &str) -> Option<&'static [u8]> {
    WEB_ASSETS
        .iter()
        .find(|(asset_key, _)| *asset_key == name)
        .map(|(_, bytes)| *bytes)
}

/// Return the SPA entry page if the bundle is embedded.
pub fn index_html() -> Option<&'static [u8]> {
    lookup("/").map(|(bytes, _)| bytes)
}

/// Serve an embedded page or a plain-text 503 if the bundle is missing.
pub fn page_response(
    page: Option<&'static [u8]>,
    not_embedded: &'static str,
) -> (u16, &'static str, &'static [u8]) {
    match page {
        Some(body) => (200, "text/html; charset=utf-8", body),
        None => (503, "text/plain; charset=utf-8", not_embedded.as_bytes()),
    }
}

/// MIME type appropriate for an embedded asset key.
pub(crate) fn mime_for(key: &str) -> &'static str {
    match key.rsplit_once('.').map(|(_, extension)| extension) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("json" | "map") => "application/json",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
