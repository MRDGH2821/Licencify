# REUSE 3.3 CLI and configuration redesign

Following [ADR 0019](0019-standalone-reuse-workflow.md), Licencify replaces its legacy single-project commands (`add`, `apply`, `update`, `scan`, top-level `list`/`search`/`detect`, `cache info`/`fetch-all`, `config init`) with a REUSE-aligned, job-oriented CLI (`init`, `annotate`, `check`, `report`, `sync`, `licence`, `readme`, `config`, `cache`), without temporary aliases.
CLI ergonomics follow `cli-for-agents` and `unix-cli`: global `--no-input` (`LICENCIFY_NO_INPUT=1`), consistent `-y`/`--yes` and `-n`/`--dry-run`, `--json`, exit codes `0`/`1`/`2`/`75`, strict `stdout`/`stderr` separation, `NO_COLOR`, copy-pasteable `--help` examples, and atomic writes.

Configuration expands from a single root file with `[[subdirs]]` to nested project configs (`licencify.toml`, `.licencify.toml`, `.config/licencify.toml`, `.config/.licencify.toml`, `.config/licencify/config.toml` and `.local.toml` overrides) where `licencify.toml` extends `REUSE.toml` (`version = 1`, `licencify-version = 1`).
Path overrides use REUSE `[[annotations]]` pattern matching (`*`, `**`) and `closest`/`aggregate`/`override` precedence; `REUSE.toml` stays synced only during file-mutating commands (`init`, `annotate`, `sync`).

SPDX exceptions (`data/exceptions.json`) follow the same embedded/cached/template lookup path as licences, Git `user.name`/`user.email` require explicit acceptance before becoming copyright metadata, and `build.rs` switches `SCHEMA_URL` from `main` to the matching Git tag on marked release builds. Full details live in [the reconciled product spec](../superpowers/specs/2026-09-30-licencify-product-spec.md) and [the REUSE decision record](../superpowers/specs/2026-12-01-reuse-decisions.md).

This supersedes [ADR 0016](0016-project-licences-are-applied.md) and amends [ADR 0009](0009-project-config-uses-the-prj-directory.md), [ADR 0012](0012-three-audit-findings-were-rejected.md), [ADR 0013](0013-config-get-list-set.md), [ADR 0014](0014-cache-update-and-fetch.md), [ADR 0015](0015-config-schema-is-a-cargo-example.md), and [ADR 0018](0018-author-and-email-come-from-git.md).
