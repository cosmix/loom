//! The tunables surface for retrieval.
//!
//! Every OPERATOR-TUNABLE threshold the ranking, packing and hook paths depend
//! on lives here as a field of [`RetrievalConfig`], loaded once per retrieval
//! and threaded down as a `&RetrievalConfig` parameter. No global, no
//! `OnceLock`, no re-read partway through a pipeline: two callers in one
//! process must be able to retrieve against different roots without one
//! silently inheriting the other's tunables.
//!
//! Not every constant retrieval depends on lives here: a fixed STRUCTURAL
//! bound with no plausible reason to differ between checkouts stays as a
//! file-local `const` next to the algorithm it shapes instead — see
//! `rank_source::MAX_SOURCE_CANDIDATES` and the seed/neighbor bounds in
//! `rank_source::expand`. The line is "would an operator ever want to change
//! this per project", not "is it a number".
//!
//! ## The file
//!
//! `<main project root>/.loom/config.toml`, table `[retrieval]`, every key
//! optional:
//!
//! ```toml
//! [retrieval]
//! stop_df_ratio = 0.10
//! stop_rescue_max_ratio = 0.25
//! min_query_token_len = 3
//! df_ident_max = 5
//! test_path_factor = 0.4
//! min_knowledge_terms = 2
//! knowledge_curated_prior = 5.0
//! plan_prose_prior = 10.0
//! prompt_budget_tokens = 1500
//! stage_brief_budget_tokens = 3000
//! max_payload_bytes = 16384
//! keep_base_graphs = 3
//! graph_cache_budget_bytes = 2147483648
//! reconcile_debounce_secs = 600
//! reconcile_stale_lock_secs = 1800
//! prose_roots = ["doc"] # default: the project's docs root
//! ```
//!
//! **This is not `.loom/work/config.toml`.** That file is loom's plan and
//! orchestration state (see [`crate::fs::work_dir`]) and has nothing to do with
//! retrieval; the two are different files, in different directories, read by
//! different code. Do not merge them.
//!
//! ## Never an error
//!
//! [`RetrievalConfig::load`] returns [`RetrievalConfig::default`] for an absent
//! file, an unreadable file, a file that is not TOML, and a `[retrieval]` value
//! that is not a table. Retrieval is on the hot path of signal generation and
//! the prompt hook, where a hard failure costs an agent its Knowledge Brief; a
//! typo in an optional tuning file must never be able to do that. Out-of-range
//! values clamp or fall back per field rather than rejecting the file, so one
//! bad key cannot discard twelve good ones.

mod values;

use crate::context::schema::BRIEF_FRAME_TOKENS;
use crate::fs::docs_root::DocsRoot;
use std::path::{Path, PathBuf};
use toml::{Table, Value};
use values::{budget, count, prior, prose_roots, ratio, seconds};

/// Path of the config file, relative to the main project root.
const CONFIG_RELPATH: &str = ".loom/config.toml";

/// Smallest accepted token/byte budget.
///
/// Every pack this crate renders is charged [`BRIEF_FRAME_TOKENS`] before a
/// single item is considered (see `ContextPack::recompute_estimate`), so a
/// budget at or below that frame cost cannot even pay for the frame, let
/// alone one item — honouring it would silently produce empty output
/// forever. Defined off `BRIEF_FRAME_TOKENS` rather than as an independent
/// round number so the two constants cannot drift apart again: however
/// `BRIEF_FRAME_TOKENS` moves, the floor keeps the same room above it.
///
/// 128 tokens of headroom is roughly one small excerpted chunk, or several
/// `Required but unmet` lines. Nothing here asserts that relation, because
/// there is no constant for "the cheapest possible item" to check it against —
/// an item costs whatever its own text renders to. An assert of the form
/// `BRIEF_FRAME_TOKENS + 128 > BRIEF_FRAME_TOKENS` would hold for every value
/// the frame could ever take, and so would guard nothing.
pub const MIN_BUDGET_TOKENS: usize = BRIEF_FRAME_TOKENS + 128;

/// Smallest accepted `max_payload_bytes`.
///
/// Deliberately its own constant rather than [`MIN_BUDGET_TOKENS`]: that floor
/// is derived from [`BRIEF_FRAME_TOKENS`], a TOKEN cost policing a TOKEN
/// budget, and is only a sane BYTE floor today by coincidence. Deriving
/// `max_payload_bytes`'s floor from it would let a future change to
/// `BRIEF_FRAME_TOKENS` silently move a BYTE ceiling it has no relationship
/// to. 256 bytes is comfortably below any real hook payload, which is a JSON
/// envelope around a rendered brief.
const MIN_PAYLOAD_BYTES: usize = 256;

/// Largest accepted token/byte budget.
const MAX_BUDGET: usize = 100_000;

/// Tunables for one retrieval, threaded through the pipeline by reference.
#[derive(Debug, Clone, PartialEq)]
pub struct RetrievalConfig {
    /// A query term is corpus-ubiquitous, and dropped, when its document
    /// frequency exceeds `corpus_size * stop_df_ratio`.
    pub stop_df_ratio: f32,
    /// Ceiling, as a fraction of the corpus, on the document frequency of a
    /// term the rescue floor may put back when stopwording dropped the WHOLE
    /// query. Deliberately looser than `stop_df_ratio` — below it the rescue
    /// is vacuous, since nothing dropped for ubiquity could ever clear it.
    pub stop_rescue_max_ratio: f32,
    /// Shorter query terms are dropped unless backticked in the raw prompt.
    pub min_query_token_len: usize,
    /// Highest document frequency at which a term still counts as corpus-rare,
    /// and so may admit an exact-match rung on its own.
    pub df_ident_max: usize,
    /// Multiplier applied to a source node's total score when its file is a
    /// test file. Ordering pressure, not exclusion.
    pub test_path_factor: f32,
    /// Distinct surviving query terms an item must match to satisfy the
    /// hook's emit floor on its own.
    ///
    /// The name predates the floor covering both channels — it now gates a
    /// source node exactly the same way it gates a knowledge chunk (see
    /// `commands::hook::user_prompt_compose::clears_emit_floor`), because a
    /// knowledge-only floor blacks out retrieval entirely in a checkout with a
    /// mapped source graph but no curated knowledge tree. Left unrenamed
    /// deliberately: every reference below and the `[retrieval]` TOML key
    /// would need to move together with no alias, for a name change that
    /// changes no behavior.
    pub min_knowledge_terms: usize,
    /// Additive score prior for curated knowledge over indexed prose. A score
    /// increment, not a ratio — it is deliberately greater than 1.
    pub knowledge_curated_prior: f32,
    /// Further additive demotion for prose under [`Self::plans_dir`]: plan files
    /// and their briefs are instructions for past work, and must not outrank
    /// the code or curated knowledge they describe.
    pub plan_prose_prior: f32,
    /// Project-relative plans directory of the docs root. Derived under
    /// [`Self::load`], never a TOML key; `doc/plans` under [`Self::default`].
    pub plans_dir: PathBuf,
    /// Token budget for a pack retrieved by the user-prompt hook.
    pub prompt_budget_tokens: usize,
    /// Token budget for a pack rendered into a stage spawn brief.
    pub stage_brief_budget_tokens: usize,
    /// Largest hook payload emitted, in bytes.
    pub max_payload_bytes: usize,
    /// Base graph files retained besides the ones `state.json` references.
    pub keep_base_graphs: usize,
    /// Byte budget over the published base graphs and their resolved views in
    /// one main cache (`graph/base` plus `graph/view`), shared by every
    /// worktree. The oldest unprotected revision is evicted first.
    pub graph_cache_budget_bytes: usize,
    /// Minimum seconds between background reconcile attempts. `0` means every
    /// attempt is allowed to proceed.
    pub reconcile_debounce_secs: u64,
    /// Age at which a reconcile lock may be taken over, in seconds.
    pub reconcile_stale_lock_secs: u64,
    /// Project-relative directories whose prose is indexed into the structural
    /// catalog. An explicitly empty list means "index no prose". Unset, it is
    /// the project's docs root under [`Self::load`] and `doc` under
    /// [`Self::default`].
    pub prose_roots: Vec<String>,
}

impl Default for RetrievalConfig {
    fn default() -> Self {
        Self {
            stop_df_ratio: 0.10,
            stop_rescue_max_ratio: 0.25,
            min_query_token_len: 3,
            df_ident_max: 5,
            test_path_factor: 0.4,
            min_knowledge_terms: 2,
            knowledge_curated_prior: 5.0,
            plan_prose_prior: 10.0,
            plans_dir: DocsRoot::default().plans(),
            prompt_budget_tokens: 1500,
            stage_brief_budget_tokens: 3000,
            max_payload_bytes: 16384,
            keep_base_graphs: 3,
            graph_cache_budget_bytes: 2 * 1024 * 1024 * 1024,
            reconcile_debounce_secs: 600,
            reconcile_stale_lock_secs: 1800,
            prose_roots: vec!["doc".to_string()],
        }
    }
}

impl RetrievalConfig {
    /// Read `<project_root>/.loom/config.toml`, falling back to
    /// [`Self::default`] on every failure. Never returns an error: see the
    /// module docstring for why retrieval must not be killable by this file.
    ///
    /// `project_root` is the **main** project root — the one
    /// [`crate::context::store::ContextStore`] resolves its cache under. In a
    /// linked worktree, `.loom/` is the main repository's, so a stage running
    /// in `.worktrees/<stage-id>/` reads the same tunables the host does
    /// instead of silently falling back to defaults.
    pub fn load(project_root: &Path) -> Self {
        let path = project_root.join(CONFIG_RELPATH);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            // An absent file is the overwhelmingly common case and is not
            // worth a log line; anything else means the file exists and could
            // not be read, which the operator wants to know about.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Self::defaults_in(project_root)
            }
            Err(error) => {
                tracing::warn!(path = %path.display(), %error, "could not read the retrieval config; using defaults");
                return Self::defaults_in(project_root);
            }
        };

        let document: Table = match text.parse() {
            Ok(document) => document,
            Err(error) => {
                tracing::warn!(path = %path.display(), %error, "could not parse the retrieval config; using defaults");
                return Self::defaults_in(project_root);
            }
        };

        match document.get("retrieval").and_then(Value::as_table) {
            Some(table) => Self::from_retrieval_table(table, project_root),
            None => Self::defaults_in(project_root),
        }
    }

    /// [`Self::default`] with `prose_roots` set to the docs root of
    /// `project_root`, so a file that leaves `prose_roots` unset indexes the
    /// project's own prose tree. A root that cannot be resolved (conflicting
    /// trees, a bad preference) keeps `doc`: retrieval is never an error.
    fn defaults_in(project_root: &Path) -> Self {
        let mut config = Self::default();
        if let Ok(root) = crate::fs::docs_root::docs_root_for(project_root) {
            config.prose_roots = vec![root.name().to_string()];
            config.plans_dir = root.plans();
        }
        config
    }

    /// Merge a `[retrieval]` table over the defaults, key by key.
    ///
    /// Driven by what the FILE holds rather than by what the struct holds, so
    /// an unrecognized key is caught by the same `match` that dispatches the
    /// recognized ones. A separate list of known keys would be a second copy
    /// of the arms below, free to drift the moment a tunable is added.
    fn from_retrieval_table(table: &Table, project_root: &Path) -> Self {
        let mut config = Self::defaults_in(project_root);
        for (key, value) in table {
            config.apply(key, value);
        }
        config
    }

    /// Apply one `[retrieval]` key, keeping the current value — the default,
    /// since nothing else writes these — when the new one is missing, wrongly
    /// typed or out of range. One bad key costs only its own field.
    fn apply(&mut self, key: &str, value: &Value) {
        match key {
            "stop_df_ratio" => self.stop_df_ratio = ratio(value, key, self.stop_df_ratio),
            "stop_rescue_max_ratio" => {
                self.stop_rescue_max_ratio = ratio(value, key, self.stop_rescue_max_ratio);
            }
            "min_query_token_len" => {
                self.min_query_token_len = count(value, key, self.min_query_token_len);
            }
            "df_ident_max" => self.df_ident_max = count(value, key, self.df_ident_max),
            "test_path_factor" => self.test_path_factor = ratio(value, key, self.test_path_factor),
            "min_knowledge_terms" => {
                self.min_knowledge_terms = count(value, key, self.min_knowledge_terms);
            }
            "knowledge_curated_prior" => {
                self.knowledge_curated_prior = prior(value, key, self.knowledge_curated_prior);
            }
            "plan_prose_prior" => {
                self.plan_prose_prior = prior(value, key, self.plan_prose_prior);
            }
            "prompt_budget_tokens" => {
                self.prompt_budget_tokens =
                    budget(value, key, self.prompt_budget_tokens, MIN_BUDGET_TOKENS);
            }
            "stage_brief_budget_tokens" => {
                self.stage_brief_budget_tokens = budget(
                    value,
                    key,
                    self.stage_brief_budget_tokens,
                    MIN_BUDGET_TOKENS,
                );
            }
            "max_payload_bytes" => {
                self.max_payload_bytes =
                    budget(value, key, self.max_payload_bytes, MIN_PAYLOAD_BYTES);
            }
            "prose_roots" => {
                if let Some(roots) = prose_roots(value, key) {
                    self.prose_roots = roots;
                }
            }
            _ => self.apply_graph_key(key, value),
        }
    }

    /// Apply one source-graph cache or reconcile key, as [`Self::apply`] does.
    fn apply_graph_key(&mut self, key: &str, value: &Value) {
        match key {
            "keep_base_graphs" => self.keep_base_graphs = count(value, key, self.keep_base_graphs),
            "graph_cache_budget_bytes" => {
                self.graph_cache_budget_bytes = count(value, key, self.graph_cache_budget_bytes);
            }
            "reconcile_debounce_secs" => {
                self.reconcile_debounce_secs = seconds(value, key, self.reconcile_debounce_secs);
            }
            "reconcile_stale_lock_secs" => {
                self.reconcile_stale_lock_secs =
                    seconds(value, key, self.reconcile_stale_lock_secs);
            }
            unknown => tracing::debug!(key = %unknown, "ignoring an unknown [retrieval] key"),
        }
    }
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
