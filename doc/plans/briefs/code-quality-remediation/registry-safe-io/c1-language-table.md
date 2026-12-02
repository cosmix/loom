# registry-safe-io / C1: one language table

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal
Language facts live in three places that disagree: `language.rs` (skill names, registry domains, `language_for_path` through `DIALECTS`), `language/evidence.rs` (`MARKERS`, `project_kind`, extension rules) and the plan lint consts in `v2_lints/registry_domains.rs`. You add `crate::language::registry`, one table of 16 languages, and make those three read it. Kotlin, Scala, Swift, Elixir and Dart gain extension entries (today they have manifests and test profiles and no extension), and the Rust and Python registry lists gain the two hosts the lint already requires.

`detect_languages_from_files` still answers nothing for the five new rows (`detect_languages_from_files(&["src/a.kt".to_string()])` stays empty), because `language_for_path` maps a row to a `DetectedLanguage` and the five have no variant; do not add variants. The skill selector for a stage's files stops going through `DetectedLanguage` and reads the table's `skill` field instead (step 8), so a stage scoped to `src/Main.kt` in a project with no Kotlin manifest gets the `kotlin` skill. That is the one behaviour change of this unit: for the 11 languages with a variant the table's `skill` equals `skill_name()`, so their selection is unchanged.

## Files owned
- Create `src/language/registry.rs`.
- Edit `src/language.rs` (the parent module file: it holds `DetectedLanguage` and must declare `pub(crate) mod registry;`; the contract session already added `#[cfg(test)] mod registry_contract_tests;`, so add that line only if `rg -n 'registry_contract_tests' src/language.rs` finds nothing), `src/language/evidence.rs`, `src/language/tests.rs`, `src/language/evidence_tests.rs` (only if a changed name forces it), `src/plan/schema/validation/v2_lints/registry_domains.rs`.
- Edit `src/context/extract/dialect.rs` for its module comment only (step 7).
- Edit `src/skills/project/scope.rs` (the file-scope loop of `for_files` only, step 8) and `src/skills/project/tests.rs` (one added test, step 8).
- Not yours, unchanged on purpose: the rest of `src/skills/**`, `src/context/census/**`, `src/verify/context.rs`, `src/plan/schema/validation/preflight_commands.rs`, `src/stage_cache/install_roots.rs`, the grammar dialects and the test profiles. Their manifest lists are policy subsets (census sub-project markers, the six project-root probes, tool-to-manifest pairs, install-root refusals incl. `.git` and `Makefile`), not language tables; deriving them would change census boundaries.

## Read only
`src/language/registry_contract_tests.rs` (frozen; it exists before you start). `DIALECTS` in `src/context/extract/dialect.rs` (code not yours, only its module comment) and `src/testrun/languages.rs` are not yours; `skill_for` in the latter is live (`orchestrator/signals/contract.rs`), leave it.

## Start from
`DetectedLanguage::{skill_name, registry_domains}`, `project_languages`, `language_for_path`, `suggested_network_domains` in `src/language.rs`; `MARKERS`, `LanguageEvidence::project_kind`, `add_extensions`, `add_package` in `evidence.rs`; consts `NPM`, `CRATES`, `PYPI`, `GO_PROXY` and their uses in `registry_need`.

## Steps
1. `registry.rs`: `pub struct LanguageSpec { pub id: &'static str, pub extensions: &'static [&'static str], pub manifests: &'static [&'static str], pub manifest_suffixes: &'static [&'static str], pub registry_domains: &'static [&'static str], pub skill: Option<&'static str> }`; `pub static LANGUAGES: &[LanguageSpec]`; `pub fn by_extension(extension: &str) -> Option<&'static LanguageSpec>` (extension without the dot, ASCII case-insensitive, first row wins); `pub fn by_id(id: &str) -> Option<&'static LanguageSpec>`. Rows (ids are the `DIALECTS` ids; `skill` is the bare skill name, e.g. `golang`):

| id | extensions | manifests | suffixes | registry_domains | skill |
| --- | --- | --- | --- | --- | --- |
| rust | rs | Cargo.toml | | crates.io, index.crates.io, static.crates.io | rust |
| typescript | ts, mts, cts, tsx | tsconfig.json | | registry.npmjs.org | typescript |
| javascript | js, mjs, cjs, jsx | package.json | | registry.npmjs.org | javascript |
| python | py, pyi | pyproject.toml, setup.py, requirements.txt, Pipfile, poetry.lock | | pypi.org, files.pythonhosted.org | python |
| go | go | go.mod, go.sum | | proxy.golang.org | golang |
| java | java | pom.xml, build.gradle, settings.gradle | | repo.maven.apache.org, plugins.gradle.org, services.gradle.org | java |
| kotlin | kt, kts | build.gradle.kts, settings.gradle.kts | | the three Java hosts | kotlin |
| scala | scala, sc | build.sbt | | none | scala |
| csharp | cs | none | .csproj, .sln, .slnx | api.nuget.org | csharp |
| ruby | rb, rake, gemspec | Gemfile | .gemspec | rubygems.org | ruby |
| php | php | composer.json | | repo.packagist.org | php |
| swift | swift | Package.swift | | none | swift |
| elixir | ex, exs | mix.exs | | none | elixir |
| c | c | none | | none | c |
| cpp | cc, cpp, cxx, hh, hpp, hxx, h | CMakeLists.txt, meson.build, conanfile.txt, conanfile.py, vcpkg.json | | none | cpp |
| dart | dart | pubspec.yaml | | none | dart |

2. `language.rs`: add a private `DetectedLanguage::id(&self) -> &'static str` (`Go` is `go`, `Cpp` is `cpp`, the rest lowercase) and `from_id(&str) -> Option<DetectedLanguage>` (the 11 ids; the other five return `None`). `skill_name()` and `registry_domains()` return the table's values (`by_id(self.id())`); delete their match arms. `language_for_path` takes the file name's extension with `Path::extension`, calls `registry::by_extension`, then `from_id`; remove the `dialect_for_path` and `NodeLanguage` imports. `DetectedLanguage` stays at 11 variants and keeps its derives. Rewrite the doc comments that name `DIALECTS` or `dialect_for_path` (on `detect_languages_from_files` and `language_for_path`) to say the extension mapping comes from `registry::by_extension` and that Kotlin, Scala, Swift, Elixir and Dart have table rows but no `DetectedLanguage`, so a path with one of their extensions maps to `None`.
3. `suggested_network_domains` keeps its shape: the supported set is still `project_languages` plus the Kotlin branch, so a lone `build.sbt` suggests nothing. The Kotlin branch pushes the `kotlin` row's domains instead of `DetectedLanguage::Java`.
4. `evidence.rs`: `MARKERS` is replaced by a lookup of each `LanguageEvidence`'s row through `registry::by_id` (private `id()` on `LanguageEvidence`, the ids above) and its `manifests`; `project_kind` returns that row's `skill` (it is `golang` for Go today, and every other value equals the row's skill). Skip `package.json` in the generic marker loop: `add_package` decides TypeScript or JavaScript. `add_extensions` uses `manifest_suffixes` (csproj/sln/slnx map to CSharp, gemspec to Ruby; match the extension without dot against the suffix without its dot, lowercase).
5. `registry_domains.rs`: delete `NPM`, `CRATES`, `PYPI`, `GO_PROXY`; add a private `domains(id: &str) -> Domains` that returns `registry::by_id(id)`'s `registry_domains` or `&[]`, and call it with `"typescript"`, `"rust"`, `"python"`, `"go"` where the consts were used. Do it at call time; the table is a `static`, not usable in a `const`.
6. `language/tests.rs`: `test_registry_domains` asserts the old Rust and Python lists (lines near 139 and 142); change them to the new lists in the table. This is a planned integrity event; change no other assertion. Add no test of your own for the table: the frozen contract file covers it.
7. `src/context/extract/dialect.rs`: its module comment says stage and skill file detection shares this extension registry. Replace that sentence with: project and file-glob detection (`crate::language`) reads its own table, `crate::language::registry`, and `language::tests::test_every_dialect_extension_maps_to_a_language` ties every extension here to a language. Change no code in that file.
8. Skill selection by file. In `src/language.rs` add `pub(crate) fn skill_for_path(path: &str) -> Option<&'static str>`: isolate the file name exactly as `language_for_path` does (`path.rsplit(['/', '\\']).next()`), take its extension with `Path::extension`, return `registry::by_extension(ext)?.skill`. It handles a glob such as `src/**/*.kt` the same way (`*.kt` has extension `kt`). In `src/skills/project/scope.rs::for_files`, replace the inner loop `for language in crate::language::detect_languages_from_files(std::slice::from_ref(file))` with `if let Some(skill) = crate::language::skill_for_path(file)`, inserting `ProjectType { kind: skill.to_string(), path: <same parent as today> }` when no selected kind equals `skill`. Leave `compatible` as it is (a file with no variant stays compatible with every kind, as today). Add `file_only_scope_selects_the_table_skill` to `src/skills/project/tests.rs`: a `ProjectProfile` with an empty `types` and `packages` (root a `TempDir`), `for_files` on each of `src/Main.kt`, `src/App.scala`, `Sources/App.swift`, `lib/app.ex` and `lib/main.dart` returns exactly one `ProjectType` whose `kind` is `kotlin`, `scala`, `swift`, `elixir` and `dart` respectively, and `for_files(&["src/**/*.rs".into()])` still returns kind `rust`.

## Traps
- `suggest(&["build.sbt"])` must stay empty and `suggest(&["meson.build"])` must stay GitHub only: these are pinned in `language/tests.rs`.
- `test_every_dialect_extension_maps_to_a_language` requires every `DIALECTS` extension in the table; the extension lists above are copied from `DIALECTS`. Check them against `src/context/extract/dialect.rs` before you finish.
- `javascript` has `package.json` and `typescript` has `tsconfig.json`; `add_package` still prefers TypeScript when `package.json` names a `typescript` dependency.
- Skill directories `skills/loom-<skill>/SKILL.md` exist for all 16; `test_every_variant_has_a_skill_directory` pins the 11.
- Do not delete `testrun::languages::skill_for` and do not change census boundaries.
- A duplicate extension in two rows would make `by_extension` order-dependent; there is none today.

## Done when
- Contracts `kotlin-source-has-a-language` and `rust-registry-domains-match-the-lint` pass (the main agent runs them once the whole wave has returned).
- `rg 'crates[.]io|pypi[.]org|npmjs[.]org|proxy[.]golang[.]org|maven[.]apache|gradle[.]org|nuget[.]org|packagist[.]org|rubygems[.]org' src/language.rs src/plan/schema/validation/v2_lints/registry_domains.rs` prints nothing (no comment of yours names a registry host either).
- `rg -n 'registry::by_extension' src/language.rs` and `rg -n 'registry::by_id' src/language/evidence.rs` each print a line.
- `rg -n 'skill_for_path' src/skills/project/scope.rs` prints a line, and `rg -n 'detect_languages_from_files' src/skills/project/scope.rs` prints only the `compatible` line.
- Contract `file-scope-selects-the-table-skill` passes (the main agent runs it once the whole wave has returned).

## Proof
The test targets do not compile while the other wave-1 units are unfinished (the frozen contract files name their items), so prove the library only:
```bash
cd loom
cargo check --lib
```
The main agent runs `cargo test --lib language::`, `skills::`, `plan::schema::validation::v2_lints` and the clippy gate after the wave.
