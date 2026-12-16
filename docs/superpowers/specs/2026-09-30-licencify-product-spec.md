# Licencify Product Specification

**Status:** Reconciled target specification incorporating the REUSE 3.3 and CLI redesign decisions (Decisions 1–76 in [the REUSE decision record](./2026-12-01-reuse-decisions.md)). This defines target behaviour; implementation status must be checked against the current code separately, and a new implementation plan is required to supersede [the 2026-09-30 plan](../plans/2026-09-30-licencify-product.md).

## Purpose

Licencify is a standalone Rust command-line tool for achieving and maintaining [REUSE 3.3](https://reuse.software/spec-3.3/) compliance, selecting open-source licences or proprietary notices, rendering licence and exception texts, and optionally updating project metadata and READMEs.
It operates without requiring Python or the external REUSE tool (which serves as a compatibility reference), using the SPDX licence and exception lists with local templates and a shared user-level SPDX cache.

## Goals

- Support the full REUSE 3.3 compliance workflow by default: file headers, adjacent `.license` files, `REUSE.toml`, `LICENSES/` files, compliance checks, and SPDX 2.3 tag-value reports.
- Make licence and exception discovery, validation, and common templates available offline, with broader SPDX coverage cached on demand.
- Apply configuration consistently across global defaults, nested project configuration files (`licencify.toml` extending `REUSE.toml`), local overrides, and explicit CLI options.
- Update project manifests and Markdown READMEs safely when explicitly requested.
- Provide predictable, script- and agent-friendly CLI behaviour with previews, confirmation controls, machine-readable JSON output, strict `stdout`/`stderr` separation, and distinct exit codes.

## CLI Conventions

All commands follow [cli-for-agents](../../../.agents/skills/cli-for-agents/SKILL.md) and [unix-cli](../../../.agents/skills/unix-cli/SKILL.md) conventions:

- Running `licencify` with no subcommand prints top-level help. Existing legacy commands (`add`, `apply`, `update`, `scan`, `list`, `search`, `detect`, `cache info`, `cache fetch-all`, `config init`) are removed without temporary aliases; explain incompatible changes and migration paths.
- **Global flags:** `-v`/`--verbose` (report each resolved setting's source without printing its value), `-q`/`--quiet` (suppress non-error warnings, mutually exclusive with `--verbose`), `--no-input` (plus `LICENCIFY_NO_INPUT=1` env fallback to disable all prompts and fail fast with an actionable fix), `-h`/`--help`, and `-V`/`--version`.
- **Standardized action flags:** Mutating and destructive commands (`init`, `annotate`, `sync`, `licence add`, `readme update`, `config migrate`, `cache clear`) support `-n`/`--dry-run` (preview only) and `-y`/`--yes` (skip confirmation prompts). `--year` and `--format` are long-only.
- **Machine-readable output:** `--json` is supported on all inspection and mutating commands (`check`, `licence list`/`search`/`show`/`detect`, `readme check`/`update`, `config get`/`list`/`set`/`migrate`, `cache`, `init`, `annotate`, `sync`).
- **Exit codes:** `0` (success), `1` (compliance findings, drift, partial batch failure, or runtime error), `2` (CLI usage error or missing required input under `--no-input`), and `75` (`EX_TEMPFAIL` for transient upstream/network failures).
- **Streams, help, and writes:** Write data, JSON payloads, and SPDX reports to `stdout`; write errors, warnings, prompts, and progress to `stderr`. Respect `NO_COLOR` and non-TTY output. Every `--help` includes 2–4 copy-pasteable `Examples:`. Modify files using atomic writes and preserve existing files on write failure.

## User-facing requirements

### Licence and exception discovery (`licencify licence`)

`licencify licence` (accepting `license` as a spelling alias) provides discovery, inspection, text placement, and detection:

1. The embedded `data/licenses.json` and `data/exceptions.json` indexes provide offline validation, listing, searching, and metadata (including name, deprecation status, OSI/FSF status, and references). Valid cached index files in `SPDX-Cache/` take precedence; unreadable or invalid cached indexes warn and fall back to the embedded data.
2. `licence list` (`--osi-only`, `--fsf-only`, `-l`/`--limit <N>`, `--exceptions`, `--json`) lists available SPDX licences or exceptions offline.
3. `licence search <QUERY>` (`--osi-only`, `--fsf-only`, `--exceptions`, `--json`) searches identifiers and names offline.
4. `licence show <ID>` (`--json`) displays SPDX metadata and plain text for a licence or exception ID. Deprecated SPDX identifiers are permitted with a compatibility warning and a suggested replacement when identifiable; they are never replaced silently.
5. `licence add <ID>...` (`-a`/`--author`, `--company`, `--email`, `--year`, `-n`/`--dry-run`, `-y`/`--yes`, `--json`) places rendered text files in `LICENSES/` without assigning them to project files (leaving them unused until referenced).
6. `licence detect <FILE>` (`--json`) inspects `<FILE>` for distinctive licence-text signatures as evidence rather than a guarantee. A single generic phrase such as "version 2.0" is insufficient; `Apache-2.0` detection requires both an Apache-specific and a version-specific signature.
   Proprietary notices are reported as `proprietary` (`LicenseRef-Proprietary`). Missing, unreadable, or unrecognised files are reported cleanly without an internal process exit.

### Setup, annotation, and synchronisation (`init`, `annotate`, `sync`)

1. **`init [PATHS...]`** guides project setup (or accepts `--licence`/`--license <EXPR>`, `-a`/`--author`, `--company`, `--email`, `--year`, `--style <auto|header|license-file|reuse-toml>`, `--format <txt|html|md>`, `--basename <licence|license|copying>`, `--update-manifest`/`--no-update-manifest`, `--update-readme`/`--no-update-readme`, `-n`/`--dry-run`, `-y`/`--yes`, `--json`).
   It creates the root shared config when absent (preserving existing configuration unless explicitly changed), selects files (defaulting to all REUSE-covered files), previews planned changes, and applies them after confirmation.
2. **`annotate [PATHS...]`** adds, augments (`--augment`), or replaces (`--replace`) copyright and licence metadata on selected files (defaulting to all REUSE-covered files), accepting `--licence`/`--license <EXPR>`, `-a`/`--author`, `--year`, `--copyright <TEXT>`, `--style <auto|header|license-file|reuse-toml>`, `--override-reuse`, `-n`/`--dry-run`, `-y`/`--yes`, and `--json`.
   Manifest and README updates stay out of `annotate`.
3. **Annotation style and preservation:** Under `--style auto` (default), Licencify writes SPDX comment headers where the file format supports comments and adjacent `.license` files otherwise; `header`, `license-file`, or `reuse-toml` forces that mechanism.
   Existing licence declarations are preserved by default and conflicts are reported unless `--augment` or `--replace` is given (with `--replace` previews showing old and new values). Licencify never infers `AND` or `OR` from a list of licences; multi-licence files require an explicit SPDX expression.
4. **Copyright and author handling:** Adding a missing licence preserves an existing copyright notice. A file with a licence but no copyright notice is left unchanged with a request for the holder. For files missing both, user-supplied copyright/licence values are used.
   When `author` or `email` is omitted, Git `user.name` and `user.email` may be suggested when available, but require explicit user acceptance or selection before use as copyright information. Email is optional; `year` defaults to the current year; `company` defaults to `author`.
5. **`REUSE.toml` and `.reuse/dep5`:** Licencify reads existing `REUSE.toml` entries and respects their precedence. New `REUSE.toml` entries use fallback precedence by default unless `--override-reuse` selects `precedence = "override"`.
   Existing `.reuse/dep5` files are read, and when edits would require both `.reuse/dep5` and `REUSE.toml`, Licencify offers conversion to `REUSE.toml` with preview and confirmation, leaving files unchanged if semantics cannot be preserved.
6. **`sync` and automatic synchronisation:** `init` and `annotate` offer to write equivalent `[[annotations]]` REUSE declarations from `licencify.toml` into `REUSE.toml` when writing project files, previewing changes first. `licencify sync` (`-n`/`--dry-run`, `-y`/`--yes`, `--json`) runs this synchronisation on demand without editing other files.
   `[default]` acts solely as tool defaults for `init` and `annotate` and is never auto-synced as a blanket `path = "**"` rule. Conflicting REUSE declarations or conflicting `[annotations.licencify]` settings between `licencify.toml` and `REUSE.toml` in the same directory are reported for user resolution; non-conflicting entries are combined while preserving REUSE precedence and meaning.
7. **Batch safety and idempotency:** Repeating `init`, `annotate`, or `sync` must not duplicate headers or entries. If a batch fails on one file, preserve existing files, report the error, continue with remaining files, and return an incomplete/non-zero result. Non-interactive runs missing required values or confirmation stop and explain what flags are needed.

### Compliance checking and reporting (`check`, `report`)

1. **`check [PATHS...]`** (`--json`) is strictly read-only and performs REUSE 3.3 compliance checks modelled on `reuse lint`, reporting the checked REUSE version. It supports whole-project checks and selected-file checks (making scoped/filtered results explicit rather than claiming whole-project compliance).
2. **Version-control and ignore handling:** Support Git, Mercurial, Fossil, Jujutsu, and Pijul (potentially in stages). Distinguish a project with no VCS from one whose ignore rules cannot be read, and never claim a full compliance pass when required ignore rules cannot be applied.
   Configuration `ignore-patterns` (gitignore syntax relative to project root) excludes matching files from `check`; negated patterns cannot re-include VCS-ignored files. Explicitly selected ignored files are skipped with an explanation.
3. **Snippets and unsynchronised config:** `check` and `report` read and validate existing `SPDX-SnippetBegin` / `SPDX-SnippetEnd` blocks (creating/editing snippets in `annotate` is deferred). If licensing declarations exist only in `licencify.toml` and have not been written to `REUSE.toml`, `check` reports the missing REUSE information and explains that synchronisation (`licencify sync`) is needed.
4. **`report`** (`-o`/`--output <FILE>`, `--creator-person <NAME>`, `--creator-organization <NAME>`) is strictly read-only and produces an SPDX 2.3 tag-value report to `stdout` by default (or to `<FILE>`), omitting concluded licence fields by default.

### Configuration and schema (`licencify config`)

1. **Root and directory discovery:** Resolve the project root from an absolute `PRJ_ROOT` (rejecting a cwd outside `PRJ_ROOT`), then the nearest supported VCS root, then the highest ancestor with Licencify project configuration, then cwd.
   `PRJ_CONFIG_HOME` applies only to root configuration (ignoring standard root config with a warning when both exist); new root configs default to `.config/licencify/config.toml` (or `$PRJ_CONFIG_HOME/licencify/config.toml`).
2. **Supported filenames and layers:** In any project directory, recognise `licencify.toml`, `.licencify.toml`, `.config/licencify.toml`, `.config/.licencify.toml`, and `.config/licencify/config.toml`, each with a `.local.toml` override.
   Allow at most one shared file and one local override per directory (using matching names/locations when both exist; local may exist without shared; multiple candidates error). Configuration resolves across global defaults (`$XDG_CONFIG_HOME/licencify/config.toml`, restricted to `[default]` and `[template]`), shared project configs, local project configs, and explicit CLI options.
3. **REUSE extension, schema layout, versions, and precedence:** `licencify.toml` extends `REUSE.toml` with top-level `version = 1`, `licencify-version = 1`, `ignore-patterns = [...]` (removing `[scan]`),
   `[default]` (`licence` as an SPDX expression, `author`, `company`, `email`, `year`, `format`, `basename`, `update-readme`, `update-manifest`; `additional-licences` is dropped in `version = 1`), `[template]` (`paths = [...]`), and `[[annotations]]`.
   Inside `[[annotations]]`, licence and copyright declarations use REUSE keys (`SPDX-License-Identifier`, `SPDX-FileCopyrightText`, `SPDX-FileComment`), while per-path Licencify tool settings live under `[annotations.licencify]` (`company`, `email`, `year`, `format`, `basename`, `update-readme`, `update-manifest`; no `licence`, `author`, or `template-paths`).
   `REUSE.toml` containing `[annotations.licencify]` requires `licencify-version = 1`, while plain `REUSE.toml` requires only `version = 1`.
   Version compatibility is checked separately as integers in Licencify's code: newer releases support/migrate older versions, and any binary encountering a newer `version` or `licencify-version` stops and reports the unsupported version.
4. **Rule matching and combining:** Replace old `[[subdirs]]` component-prefix matching with REUSE path-pattern rules (`*`, `**`) interpreted relative to the directory each nested config covers (for `.config/`, the containing project directory).
   Each matching rule uses `closest` (default), `aggregate` (combines lists; deeper single-value setting wins), or `override` (higher override wins within the same layer); if multiple rules in one file match, the last matching rule applies.
5. **Migration:** Unversioned configs or legacy `[[subdirs]]` files stop normal operations and offer an interactive preview migration (including `[[subdirs]]` -> `[[annotations]]` path-pattern translation, reporting rules whose meaning cannot be preserved for manual review).
   Non-interactive runs report the required migration and exit. `config migrate [PATH]` (`-n`/`--dry-run`, `-y`/`--yes`, `--json`) runs migration explicitly.
6. **Keys and `config` subcommands:** Multiword Licencify keys use hyphens (underscore spellings and `licence_file_name`/`licence_name` are rejected); `REUSE.toml` uses REUSE-defined names.
   `config get <KEY>` (`--path`, `--json`), `config list` (`--path`, `--json`), and `config set <ASSIGNMENT>` (`--local`/`--global`, `--annotation <PATH-PATTERN>`, `--json`, defaulting bare keys to `[default]` in the nearest existing shared config, supporting top-level `ignore-patterns`, and targeting `[annotations.licencify]` via `--annotation`) manage settings using typed TOML values.
   Warn if a local override masks the change, error on invalid TOML/values, and warn on unknown keys (suppressed by `--quiet`). `config init` is removed.
7. **JSON Schema:** A Cargo example generates `schema/config.json`, checked by a drift test in `cargo test` (no schema CLI command).
   A `build.rs` script inspects `LICENCIFY_RELEASE_BUILD=1` and `LICENCIFY_RELEASE_TAG=vX.Y.Z`: unmarked development builds point `SCHEMA_URL` at `main`, while marked release builds require a matching tag and `schema/config.json` presence at compile time. The release workflow validates schema drift before releasing.

### Templates, cache, and network (`licencify cache`)

1. **Licence texts and `LICENSES/`:** Required plain-text licence and exception files live in `LICENSES/`. Single-licence projects also retain or create a conventional root licence file (`LICENCE`, `LICENSE`, or `COPYING` per `basename` or locale fallback); multi-licence projects do not auto-select a root licence and offer to move existing root texts into `LICENSES/` after identifying terms and previewing.
   Existing licence files are preserved by default; unused files in `LICENSES/` are reported with suggested fixes (automatic deletion is out of scope for the initial release).
2. **Template naming and migration:** Bundled and custom templates use identifier casing (`Apache-2.0.tera`, `LicenseRef-Proprietary.tera`, `.html.tera`). Legacy `proprietary.tera`/`proprietary.html.tera` and lowercase custom templates matching an SPDX ID trigger an interactive preview-and-rename offer (stopping with instructions in non-interactive runs).
3. **Rendering and source order:** Template variables are `year`, `author`, `company`, `email`, and `date`; when an annotation applies, `{{ author }}` resolves from `[default].author`, CLI `--author`, or Git (falling back to stripping an optional leading year/copyright prefix from `SPDX-FileCopyrightText`).
   Recognised SPDX placeholders are filled in both root and `LICENSES/` files without erasing unknown placeholders.
   Source order for licences and exceptions is: project templates (`${PRJ_CONFIG_HOME:-$PRJ_ROOT/.config}/licencify/templates/`), global templates (`$XDG_CONFIG_HOME/licencify/templates/`), configured `[template] paths`, cached SPDX detail, fetched SPDX detail, then bundled fallback. Existing custom templates that cannot be read or rendered fail immediately.
   Root output defaults to `txt` and supports `html` and `md` (HTML-to-Markdown conversion when visible wording is preserved, otherwise warned `.txt` fallback); `LICENSES/` files remain plain text.
4. **User-level SPDX cache:** One shared directory (`${XDG_CACHE_HOME:-$HOME/.cache}/licencify/SPDX-Cache/` or platform cache dir) stores `licenses.json`, `exceptions.json`, and `<ID>.json` detail files with no time-based expiry. Failed cache writes warn without discarding a successful fetch.
5. **`cache` subcommands:** Bare `licencify cache` (`--json`) reports directory, file count, and size in bytes. `cache update` (`--json`) refreshes `licenses.json` and `exceptions.json`. `cache fetch [ID]` (`--json`) fetches `<ID>.json` or all uncached licence and exception details.
   `cache clear` (`-n`/`--dry-run`, `-y`/`--yes`, `--json`) shows the cache location, requires confirmation (or `-y`), and removes only Licencify's `SPDX-Cache/`. Old `cache info` and `cache fetch-all` are removed.

### Manifest integration and proprietary notices

1. Retain `Cargo.toml`, `package.json`, and `pyproject.toml` updates, disabled by default and enabled together via `--update-manifest` on `init` or `update-manifest = true` in config. Malformed or failed manifests report their path and an incomplete result.
2. When a package spans files with different licences, ask for the correct package-level licence expression rather than guessing. `proprietary` selects `LicenseRef-Proprietary` for REUSE and the short copyright/"All rights reserved" notice by default (rejecting `UNLICENSED` as a Licencify input and keeping `Unlicense` distinct).
3. For proprietary packages: Cargo sets `publish = false`, removes stale `license`, and sets `license-file`; npm sets `private = true` and `license = "SEE LICENSE IN <filename>"` (never writing `LicenseRef` into npm's `license` field); Python removes stale `project.license`, records `license-files`, and warns that private publication is controlled separately.
   Switching back to an SPDX licence keeps Cargo `publish = false` and npm `private = true` with a warning. Broken notice references fail rather than writing invalid manifest metadata.

### README checking and updating (`licencify readme`)

1. README updates happen only on explicit request (`licencify readme update [PATH]` or `init --update-readme`). Initial automatic updates support Markdown READMEs only, add a licence badge and section when missing, preserve handwritten licence text, warn on stale manual references, and report without creating a file if no README exists.
2. `licencify readme check [PATH]` (`--json`) reports README licence drift and exits `1` when drift is found (or if an explicit `[PATH]` is missing), and reports cleanly without failing when no README exists by default.

## Operational and quality requirements

- Keep the README small (quickstart under 15 lines); place other documentation as Markdown under `docs/src/`.
- Release binaries are named `licencify` across all targets; CI runs `cargo audit` (with local `mise run audit`), schema drift checks, and command-level integration tests isolating filesystem state.
- Automated tests cover REUSE 3.3 compliance checking, header/`.license`/`REUSE.toml`/`.reuse/dep5`/snippet parsing, nested config resolution and migration, `licencify.toml` ↔ `REUSE.toml` sync and conflict reporting, exception fetching/caching, manifest/README safety, `--no-input`/`--dry-run`/`--yes`/`--json`, and exit codes `0`/`1`/`2`/`75`.

## Explicitly out of scope for the initial release

- Creating or editing `SPDX-SnippetBegin`/`SPDX-SnippetEnd` blocks in `annotate` (read/check only).
- Automatic deletion of unused or mismatched files in `LICENSES/`.
- Generating or validating full proprietary EULAs.
- Non-Markdown README automatic edits.
- Remote custom template registries or temporary CLI aliases for removed legacy commands.
