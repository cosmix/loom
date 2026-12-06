//! Contract test: the session wrapper exports `LOOM_DOCS_ROOT` exactly when
//! the host env carries a docs root.

use super::host_env::WrapperHostEnv;

#[test]
fn wrapper_exports_loom_docs_root() {
    let with_root = WrapperHostEnv {
        docs_root: Some("docs".into()),
        ..Default::default()
    }
    .render();
    assert!(
        with_root.contains("LOOM_DOCS_ROOT=docs"),
        "the wrapper must export LOOM_DOCS_ROOT=docs:\n{with_root}"
    );

    let without_root = WrapperHostEnv {
        docs_root: None,
        ..Default::default()
    }
    .render();
    assert!(
        !without_root.contains("LOOM_DOCS_ROOT"),
        "no root means no LOOM_DOCS_ROOT export:\n{without_root}"
    );
}
