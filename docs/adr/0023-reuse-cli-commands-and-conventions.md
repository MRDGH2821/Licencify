# REUSE CLI command surface and conventions

This ADR records the complete redesigned CLI contract for Licencify (target behaviour; supersedes the legacy `add`, `apply`, `update`, `scan`, top-level `list`/`search`/`detect`, `cache info`/`fetch-all`, and `config init` commands without temporary aliases).

## Cross-cutting conventions

- Running `licencify` with no subcommand prints top-level help. Explain removed legacy commands and migration paths in diagnostics and docs.
- **Global flags:** `-v`/`--verbose` (report each resolved setting's source without printing its value), `-q`/`--quiet` (suppress non-error warnings, mutually exclusive with `--verbose`), `--no-input` (plus `LICENCIFY_NO_INPUT=1` env fallback to disable all prompts and fail fast with an actionable fix), `-h`/`--help`, and `-V`/`--version`. `--config-target` is removed.
- **Standardized action flags:** Mutating and destructive commands (`init`, `annotate`, `sync`, `licence add`, `readme update`, `config migrate`, `cache clear`) support `-n`/`--dry-run` (preview only) and `-y`/`--yes` (skip confirmation prompts). `--year` and `--format` are long-only.
- **Machine-readable output:** `--json` is supported on all inspection and mutating commands (`check`, `licence list`/`search`/`show`/`detect`, `readme check`/`update`, `config get`/`list`/`set`/`migrate`, `cache`, `init`, `annotate`, `sync`).
- **Exit codes:** `0` (success), `1` (compliance findings, drift, partial batch failure, or runtime error), `2` (CLI usage error or missing required input under `--no-input`), and `75` (`EX_TEMPFAIL` for transient upstream/network failures).
- **Streams, help, and writes:** Write data, JSON payloads, and SPDX reports to `stdout`; write errors, warnings, prompts, and progress to `stderr`. Respect `NO_COLOR` and non-TTY output. Every `--help` includes 2–4 copy-pasteable `Examples:`. Modify files using atomic writes and preserve existing files on write failure.

## Subcommands

- **`init [PATHS...]`:** Guide project setup (defaulting to all REUSE-covered files) and create the root shared config when absent without overwriting existing configuration unless explicitly changed.
  Preserves existing declarations and skips files with conflicting headers or entries (warning the user to run `licencify annotate --augment` / `--replace`), and writes `REUSE.toml` in the covered directory `<dir>` (not `.config/`) when `--style reuse-toml` or sync applies.
  Accepts `--licence` (aliased `--license`), `-a`/`--author`, `--company`, `--email`, `--year`, `--style <auto|header|license-file|reuse-toml>`, `--format <txt|html|md>`, `--basename <licence|license|copying>`, `--update-manifest`/`--no-update-manifest`, `--update-readme`/`--no-update-readme`, `-n`/`--dry-run`, `-y`/`--yes`, and `--json`.
- **`annotate [PATHS...]`:** Add, `--augment`, or `--replace` copyright and licence metadata on selected files (defaulting to all REUSE-covered files).
  Accepts `--licence`/`--license`, `-a`/`--author`, `--year`, `--copyright <TEXT>`, `--style <auto|header|license-file|reuse-toml>`, `--override-reuse`, `-n`/`--dry-run`, `-y`/`--yes`, and `--json`. Manifest and README updates remain out of `annotate`.
- **`check [PATHS...]`:** Read-only REUSE 3.3 compliance check modelled on `reuse lint`, reporting the checked REUSE version. Supports whole-project and scoped selected-file checks, `--json`, and failure status for findings in scope.
- **`report`:** Read-only SPDX 2.3 tag-value report written to `stdout` by default or `-o`/`--output <FILE>`, with optional `--creator-person <NAME>` and `--creator-organization <NAME>`. Omits concluded licence fields by default.
- **`sync`:** Synchronise `[[annotations]]` REUSE declarations from `licencify.toml` into `REUSE.toml`, accepting `-n`/`--dry-run`, `-y`/`--yes`, and `--json`.
- **`licence` (alias `license`):**
  - `list`: `--osi-only`, `--fsf-only`, `-l`/`--limit <N>`, `--exceptions`, `--json`.
  - `search <QUERY>`: `--osi-only`, `--fsf-only`, `--exceptions`, `--json`.
  - `show <ID>`: display SPDX metadata and plain text (`--json`).
  - `add <ID>...`: place rendered `LICENSES/<ID>.txt` files without assigning them to files (`-a`/`--author`, `--company`, `--email`, `--year`, `-n`/`--dry-run`, `-y`/`--yes`, `--json`).
  - `detect <FILE>`: inspect `<FILE>` for candidate licence-text evidence (`--json`).
- **`readme`:**
  - `check [PATH]`: check the discovered Markdown README (or `[PATH]`, failing if an explicit `[PATH]` is missing) for licence drift (`--json`; exits `1` on drift, reports cleanly without creating a file if no README exists by default).
  - `update [PATH]`: update managed licence badge and section (`-n`/`--dry-run`, `-y`/`--yes`, `--json`).
- **`config`:**
  - `get <KEY>`: `--path <PATH>`, `--json`.
  - `list`: `--path <PATH>`, `--json`.
  - `set <ASSIGNMENT>`: typed TOML assignment targeting `[default]` for bare keys, top-level for `ignore-patterns`, `template.paths=<ARRAY>` for `[template].paths`, or `[annotations.licencify]` via `--annotation <PATH-PATTERN>` (creating a `[[annotations]]` entry with `path = "<PATH-PATTERN>"` if absent), with `--local`/`--global` and `--json`.
  - `migrate [PATH]`: preview and apply configuration migration (`-n`/`--dry-run`, `-y`/`--yes`, `--json`).
- **`cache`:**
  - Bare `cache`: report cache directory, file count, and size in bytes (`--json`).
  - `update`: refresh `licenses.json` and `exceptions.json` (`--json`).
  - `fetch [ID]`: fetch `<ID>.json` or all uncached licence and exception details (`--json`).
  - `clear`: show cache location and require confirmation unless `-y`/`--yes` (`-n`/`--dry-run`, `-y`/`--yes`, `--json`).

## Implementation invariants retained

- Keep `Fs`/`MemFs` abstractions and `FsGuard` test isolation so stateful filesystem tests never leak across processes or tests.
- Keep `toml_edit::DocumentMut` for comment- and formatting-preserving configuration edits, and preflight-validate inputs and targets before mutating files.
- Keep `cargo audit` in CI and `mise run audit`, release binaries named `licencify`, and command-level binary integration tests.
