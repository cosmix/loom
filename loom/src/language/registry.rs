//! Language metadata for project detection, file scopes, and registry allowlists.

pub struct LanguageSpec {
    pub id: &'static str,
    pub extensions: &'static [&'static str],
    pub manifests: &'static [&'static str],
    pub manifest_suffixes: &'static [&'static str],
    pub registry_domains: &'static [&'static str],
    pub skill: Option<&'static str>,
}

const NPM_DOMAINS: &[&str] = &["registry.npmjs.org"];
const JAVA_DOMAINS: &[&str] = &[
    "repo.maven.apache.org",
    "plugins.gradle.org",
    "services.gradle.org",
];

pub static LANGUAGES: &[LanguageSpec] = &[
    LanguageSpec {
        id: "rust",
        extensions: &["rs"],
        manifests: &["Cargo.toml"],
        manifest_suffixes: &[],
        registry_domains: &["crates.io", "index.crates.io", "static.crates.io"],
        skill: Some("rust"),
    },
    LanguageSpec {
        id: "typescript",
        extensions: &["ts", "mts", "cts", "tsx"],
        manifests: &["tsconfig.json"],
        manifest_suffixes: &[],
        registry_domains: NPM_DOMAINS,
        skill: Some("typescript"),
    },
    LanguageSpec {
        id: "javascript",
        extensions: &["js", "mjs", "cjs", "jsx"],
        manifests: &["package.json"],
        manifest_suffixes: &[],
        registry_domains: NPM_DOMAINS,
        skill: Some("javascript"),
    },
    LanguageSpec {
        id: "python",
        extensions: &["py", "pyi"],
        manifests: &[
            "pyproject.toml",
            "setup.py",
            "requirements.txt",
            "Pipfile",
            "poetry.lock",
        ],
        manifest_suffixes: &[],
        registry_domains: &["pypi.org", "files.pythonhosted.org"],
        skill: Some("python"),
    },
    LanguageSpec {
        id: "go",
        extensions: &["go"],
        manifests: &["go.mod", "go.sum"],
        manifest_suffixes: &[],
        registry_domains: &["proxy.golang.org"],
        skill: Some("golang"),
    },
    LanguageSpec {
        id: "java",
        extensions: &["java"],
        manifests: &["pom.xml", "build.gradle", "settings.gradle"],
        manifest_suffixes: &[],
        registry_domains: JAVA_DOMAINS,
        skill: Some("java"),
    },
    LanguageSpec {
        id: "kotlin",
        extensions: &["kt", "kts"],
        manifests: &["build.gradle.kts", "settings.gradle.kts"],
        manifest_suffixes: &[],
        registry_domains: JAVA_DOMAINS,
        skill: Some("kotlin"),
    },
    LanguageSpec {
        id: "scala",
        extensions: &["scala", "sc"],
        manifests: &["build.sbt"],
        manifest_suffixes: &[],
        registry_domains: &[],
        skill: Some("scala"),
    },
    LanguageSpec {
        id: "csharp",
        extensions: &["cs"],
        manifests: &[],
        manifest_suffixes: &[".csproj", ".sln", ".slnx"],
        registry_domains: &["api.nuget.org"],
        skill: Some("csharp"),
    },
    LanguageSpec {
        id: "ruby",
        extensions: &["rb", "rake", "gemspec"],
        manifests: &["Gemfile"],
        manifest_suffixes: &[".gemspec"],
        registry_domains: &["rubygems.org"],
        skill: Some("ruby"),
    },
    LanguageSpec {
        id: "php",
        extensions: &["php"],
        manifests: &["composer.json"],
        manifest_suffixes: &[],
        registry_domains: &["repo.packagist.org"],
        skill: Some("php"),
    },
    LanguageSpec {
        id: "swift",
        extensions: &["swift"],
        manifests: &["Package.swift"],
        manifest_suffixes: &[],
        registry_domains: &[],
        skill: Some("swift"),
    },
    LanguageSpec {
        id: "elixir",
        extensions: &["ex", "exs"],
        manifests: &["mix.exs"],
        manifest_suffixes: &[],
        registry_domains: &[],
        skill: Some("elixir"),
    },
    LanguageSpec {
        id: "c",
        extensions: &["c"],
        manifests: &[],
        manifest_suffixes: &[],
        registry_domains: &[],
        skill: Some("c"),
    },
    LanguageSpec {
        id: "cpp",
        extensions: &["cc", "cpp", "cxx", "hh", "hpp", "hxx", "h"],
        manifests: &[
            "CMakeLists.txt",
            "meson.build",
            "conanfile.txt",
            "conanfile.py",
            "vcpkg.json",
        ],
        manifest_suffixes: &[],
        registry_domains: &[],
        skill: Some("cpp"),
    },
    LanguageSpec {
        id: "dart",
        extensions: &["dart"],
        manifests: &["pubspec.yaml"],
        manifest_suffixes: &[],
        registry_domains: &[],
        skill: Some("dart"),
    },
];

/// Return the first row matching a dotless extension, ignoring ASCII case.
pub fn by_extension(extension: &str) -> Option<&'static LanguageSpec> {
    LANGUAGES.iter().find(|spec| {
        spec.extensions
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
    })
}

pub fn by_id(id: &str) -> Option<&'static LanguageSpec> {
    LANGUAGES.iter().find(|spec| spec.id == id)
}
