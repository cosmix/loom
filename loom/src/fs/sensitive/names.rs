//! The built-in rule: the names that are sensitive in any project.
//!
//! A name belongs here when a file called that holds a secret whatever the
//! project is. One that often does not (`*.tfvars`, `application.properties`)
//! is left to the user's extra list.

use std::os::unix::fs::MetadataExt;
use std::path::Path;

const EXACT_NAMES: &[&str] = &[
    ".env",
    ".envrc",
    ".dev.vars",
    ".netrc",
    "_netrc",
    ".pgpass",
    ".my.cnf",
    ".git-credentials",
    ".pypirc",
    ".htpasswd",
    ".dockercfg",
    ".s3cfg",
    ".boto",
    ".vault-token",
    ".credentials.json",
    "credentials",
    "credentials.json",
    "credentials.yaml",
    "credentials.yml",
    "credentials.toml",
    "credentials.ini",
    ".secrets",
    "secrets.yaml",
    "secrets.yml",
    "secrets.json",
    "secrets.toml",
    "secrets.ini",
    "secrets.properties",
    "local.settings.json",
    "kubeconfig",
    ".kubeconfig",
    "rclone.conf",
    "terraform.tfvars",
    "terraform.tfstate.backup",
    "secring.gpg",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
    "id_ecdsa_sk",
    "id_ed25519_sk",
];

const SECRET_EXTENSIONS: &[&str] = &[
    ".pem",
    ".key",
    ".p8",
    ".p12",
    ".pfx",
    ".jks",
    ".keystore",
    ".ppk",
    ".agekey",
    ".kdbx",
    ".ovpn",
    ".tfstate",
];

/// The names whose variants (`.env.local`) are env files as well.
const ENV_FAMILIES: &[&str] = &[".env.", ".dev.vars."];

/// Last dot segments that mark an env file as a committed template.
const TEMPLATE_SUFFIXES: &[&str] = &[
    "example", "sample", "template", "tpl", "dist", "defaults", "schema",
];

/// Whole names of the `<x>.env` form that are committed templates.
const TEMPLATE_ENV_NAMES: &[&str] = &["example.env", "sample.env", "template.env"];

/// File names of the public certificate bundles a system ships.
const CA_BUNDLES: &[&str] = &[
    "cert.pem",
    "cacert.pem",
    "ca-certificates.crt",
    "ca-bundle.crt",
    "ca-bundle.pem",
];

/// Whether a file of this name, owner and mode is one of the system's public
/// files and no secret of the user's: a certificate bundle, or anything root
/// owns that every user may read.
pub(super) fn is_system_file(name: &str, uid: u32, mode: u32) -> bool {
    CA_BUNDLES.contains(&name) || (uid == 0 && mode & 0o004 != 0)
}

/// [`is_system_file`] of the canonical `target`, for a link that leaves its
/// project: closing the system's bundle would break TLS for the whole session.
pub(crate) fn is_system_target(target: &Path) -> bool {
    let Some(name) = target.file_name() else {
        return false;
    };
    std::fs::metadata(target)
        .is_ok_and(|meta| is_system_file(&name.to_string_lossy(), meta.uid(), meta.mode()))
}

/// Whether a basename is sensitive under the built-in rule, ignoring ASCII case.
pub(crate) fn is_sensitive_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let name = name.as_str();
    EXACT_NAMES.contains(&name)
        || SECRET_EXTENSIONS.iter().any(|ext| name.ends_with(ext))
        || is_env_variant(name)
        || is_service_account(name)
}

/// Whether the built-in rule names the file `path`. Its directory counts for one
/// case alone: `secrets.yaml` directly in `templates` is a committed Helm
/// template, which holds placeholders.
pub(super) fn is_sensitive_path(path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    let name = name.to_string_lossy();
    let in_templates = || {
        let directory = path.parent().and_then(Path::file_name);
        directory.is_some_and(|directory| directory.eq_ignore_ascii_case("templates"))
    };
    let manifest = ["secrets.yaml", "secrets.yml"]
        .iter()
        .any(|m| name.eq_ignore_ascii_case(m));
    is_sensitive_name(&name) && !(manifest && in_templates())
}

/// Whether `name` belongs to a family of env files, templates included.
pub(crate) fn in_env_family(name: &str) -> bool {
    ENV_FAMILIES.iter().any(|family| name.starts_with(family))
}

/// Whether `text` reads as an ordinary word (`credentials`, `kubeconfig`) that
/// may as well be a subcommand, a target or a branch: only an existing file
/// tells it apart from those.
pub(crate) fn is_plain_word(text: &str) -> bool {
    !text.contains(['/', '.']) && !text.starts_with(['-', '_']) && !text.starts_with("id_")
}

fn is_env_variant(name: &str) -> bool {
    if !(in_env_family(name) || name.ends_with(".env")) {
        return false;
    }
    let last = name.rsplit('.').next().unwrap_or(name);
    !TEMPLATE_SUFFIXES.contains(&last) && !TEMPLATE_ENV_NAMES.contains(&name)
}

fn is_service_account(name: &str) -> bool {
    (name.starts_with("service-account") || name.starts_with("service_account"))
        && name.ends_with(".json")
}
