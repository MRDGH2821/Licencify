# REUSE configuration schema, nesting, and synchronisation

This ADR records the complete configuration, layering, migration, synchronisation, and JSON Schema contract for `licencify.toml` and `REUSE.toml` (amending [ADR 0009](0009-project-config-uses-the-prj-directory.md), [ADR 0012](0012-three-audit-findings-were-rejected.md), [ADR 0013](0013-config-get-list-set.md), and [ADR 0015](0015-config-schema-is-a-cargo-example.md)).

## Root, directory discovery, and filenames

- Resolve project root from an absolute `PRJ_ROOT` (rejecting a cwd outside `PRJ_ROOT`), then the nearest supported VCS root, then the highest ancestor with Licencify project configuration, then cwd.
- `PRJ_CONFIG_HOME` applies only to the root configuration; when both `PRJ_CONFIG_HOME` and a standard root configuration exist, use `PRJ_CONFIG_HOME` and warn that the standard file was ignored. New root configurations default to `.config/licencify/config.toml` (or `$PRJ_CONFIG_HOME/licencify/config.toml`).
- In each project directory, recognise `licencify.toml`, `.licencify.toml`, `.config/licencify.toml`, `.config/.licencify.toml`, and `.config/licencify/config.toml`, each with a `.local.toml` override.
- Allow at most one shared file and one local override per directory (using matching names and locations when both exist; a local file may exist without a shared file; multiple candidates error).
- Interpret paths in a nested configuration relative to the directory it covers (for a file under `.config/`, the project directory containing `.config`).

## File layout, versions, and compatibility

- `licencify.toml` extends `REUSE.toml` with top-level `version = 1`, `licencify-version = 1`, `ignore-patterns = [...]` (removing `[scan]`), `[default]`, `[template]` (`paths = [...]`), and `[[annotations]]` (removing `[[subdirs]]`).
- `[default]` holds tool defaults only (`licence` as an SPDX expression, `author`, `company`, `email`, `year`, `format`, `basename`, `update-readme`, `update-manifest`); `additional-licences` is dropped in `version = 1`.
- Inside `[[annotations]]`, licensing and copyright declarations use REUSE keys (`path`, `precedence`, `SPDX-License-Identifier`, `SPDX-FileCopyrightText`, `SPDX-FileComment`), while per-path Licencify settings live under `[annotations.licencify]` (`company`, `email`, `year`, `format`, `basename`, `update-readme`, `update-manifest`; no `licence`, `author`, or `template-paths`).
- Global user configuration (`$XDG_CONFIG_HOME/licencify/config.toml`) requires `version = 1` and `licencify-version = 1` and permits only `[default]` and `[template]`, rejecting `[[annotations]]` and `ignore-patterns`.
- Local `.local.toml` overrides require the same version headers and permit only Licencify settings (`[default]`, `[template]`, `ignore-patterns`, and `[annotations.licencify]`), rejecting REUSE `SPDX-*` declarations so compliance stays reproducible and local overrides never leak into `REUSE.toml`.
- A `REUSE.toml` containing `[annotations.licencify]` requires `licencify-version = 1`; a plain `REUSE.toml` requires only `version = 1`.
- Check `version` and `licencify-version` compatibility separately as integers in Licencify's code (no compatibility declaration keys in config files): newer releases support or migrate known older versions, and any binary encountering a newer `version` or `licencify-version` stops and reports the unsupported version.
- Multiword Licencify keys use hyphens (underscore spellings and `licence_file_name`/`licence_name` are rejected); `REUSE.toml` uses REUSE-defined names. Invalid TOML or invalid known values error; unknown keys warn (suppressed by `--quiet`).

## Resolution precedence and `config set`

- Layers resolve from lowest to highest: global defaults, shared project configurations, local project configurations, and explicit CLI flags.
- Within each project layer, combine matching `[[annotations]]` pattern rules (`*`, `**`) across nested directories using `closest` (default; nearest defining file wins), `aggregate` (combines list values; deeper single-value setting wins), or `override` (higher override wins within the same layer).
  Within a single file, matching `aggregate` entries accumulate copyright and licence lists per REUSE 3.3 while single-value `[annotations.licencify]` settings take the later matching entry; `closest` and `override` take the last matching entry.
- By default, `config set` writes to the nearest existing shared configuration (`[default]` for bare keys, top-level for `ignore-patterns`, `template.paths=<ARRAY>` for `[template].paths`, or `[annotations.licencify]` via `--annotation <PATH-PATTERN>`,
  upserting a `[[annotations]]` entry with `path = "<PATH-PATTERN>"` when absent); `--local` or `--global` selects another layer. Warn if a local value masks the change without altering the local file.

## Migration and `REUSE.toml` synchronisation

- Unversioned configurations or legacy `[[subdirs]]` files stop normal operations and offer an interactive preview migration (translating `[[subdirs]]` to `[[annotations]]` path patterns, converting `licence = "proprietary"` to `"LicenseRef-Proprietary"`, resolving old `additional-licences`,
  and reporting rules whose meaning cannot be preserved for manual review). Non-interactive runs report the required migration and exit. `config migrate` runs this explicitly.
- `[default]` acts solely as tool defaults for `init` and `annotate` and is never auto-synced as a blanket `path = "**"` rule.
- `init` and `annotate` offer to write equivalent `[[annotations]]` REUSE declarations from `licencify.toml` into `<dir>/REUSE.toml` in the covered directory `<dir>` (not `.config/`) when writing project files, previewing changes first;
  `licencify sync` runs this on demand. `check` and `report` stay read-only, and `check` reports unsynchronised `licencify.toml` REUSE declarations as missing REUSE information needing synchronisation.
- Report conflicting REUSE declarations or conflicting `[annotations.licencify]` settings between `REUSE.toml` and `licencify.toml` in the same directory for user resolution. Combine non-conflicting declarations while preserving existing REUSE precedence and meaning, leaving unsafe merges unchanged with an error.

## JSON Schema generation and build URLs

- Generate `schema/config.json` from Rust types via the existing Cargo example and verify it with the drift test in `cargo test` (no `schema` CLI command).
- A `build.rs` script inspects `LICENCIFY_RELEASE_BUILD=1` and `LICENCIFY_RELEASE_TAG=vX.Y.Z` (passed by `.github/workflows/release.yml` to both `cargo` and `cross`, with `Cross.toml` forwarding both variables via `[build.env] passthrough`): unmarked development builds default `SCHEMA_URL` to `main`,
  while marked release builds fail at compile time if the tag is missing, does not match `v<CARGO_PKG_VERSION>`, or `schema/config.json` is absent. `.github/workflows/release.yml` runs `cargo test --test config_schema` before creating a release.
