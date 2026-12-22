# Stats Export

> Export: closed label sets

## Statistics Export

`loom stats export --out <file>` (`plan_stats/export.rs`, `export/{types,convert,write}.rs`) writes one JSON file from the archive of finished plans: loom version, OS family, ceilings in force, archive coverage and per plan its stage counts, durations, gate counters, review rounds, workers by lane and tier and detected languages. The file is created new and never replaced; loom sends nothing.

- The serialised types hold no `String`, path or map. A new string-valued field needs an enum with an `Other` member. No plan, stage or project name, path, command or time of day is written.
- Two record fields are optional and absent when not recorded: `StageStats.review_rounds` and `PlanStatsRecord.languages`; the schema version is unchanged by them.
- A stage with no recorded phase spans omits `phase_secs`; zero means measured.
- `PlanStatsRecord.languages` comes from project detection, which can be truncated (20,000 entries, depth 8); the field's doc comment states the limit.
