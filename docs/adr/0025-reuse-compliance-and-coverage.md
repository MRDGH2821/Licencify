# REUSE 3.3 compliance, coverage, snippets, and detection

This ADR records the target rules for compliance checking, SPDX reporting, file coverage/annotation, ignore handling, snippets, and licence detection (amending [ADR 0018](0018-author-and-email-come-from-git.md) and superseding the old `scan` behaviour).

## Compliance check and SPDX report (`check`, `report`)

- `licencify check` is strictly read-only and follows REUSE 3.3 (`reuse lint` model), reporting the checked REUSE version. It supports whole-project checks and selected-file checks (`[PATHS...]`), making filtered or scoped checks explicit rather than claiming whole-project compliance.
- Support Git, Mercurial, Fossil, Jujutsu, and Pijul ignore rules (potentially in stages). Distinguish a project with no version-control system from one whose ignore rules cannot be read, and never claim a full result when required ignore rules cannot be applied.
- Configuration `ignore-patterns` (gitignore syntax relative to the project root) excludes matching files from `check`; negated patterns cannot re-include VCS-ignored files. Explicitly selected ignored files are skipped with an explanation.
- Read and validate existing `SPDX-SnippetBegin` / `SPDX-SnippetEnd` blocks during `check` and `report`; creating or editing snippets via `annotate` is deferred until after the initial release.
- `licencify report` is strictly read-only and emits an SPDX 2.3 tag-value report to `stdout` by default (or `-o`/`--output <FILE>`), omitting concluded licence fields by default.

## Coverage, annotation, and copyright (`init`, `annotate`)

- Users can choose comment headers, adjacent `.license` files, or `REUSE.toml` via `--style <auto|header|license-file|reuse-toml>`. Under `auto` (default), use comment headers where the file format supports comments and adjacent `.license` files otherwise.
- Select all REUSE-covered files by default or specific `[PATHS...]`. Show planned changes (including copyright and licence information for each affected file) and confirm before writing; `-n`/`--dry-run` previews only and `-y`/`--yes` skips confirmation.
- Preserve existing licence declarations by default and report conflicts unless `--augment` or `--replace` is passed (`--replace` previews show old and new values). On `init`, leave files with conflicting existing declarations unchanged and warn to run `licencify annotate --augment` or `--replace`. Never infer `AND` or `OR` from a list of licences; multi-licence files require an explicit SPDX expression.
- Preserve an existing copyright notice when adding a missing licence. Leave a file with a licence but no copyright notice unchanged and request the correct holder. For files missing both, use the user-supplied copyright holder and licence.
- Suggest Git `user.name` and `user.email` when available, but require explicit user acceptance or selection before using them as copyright metadata. Email is optional; `year` defaults to the current year; `company` defaults to `author`.
- Read existing `REUSE.toml` entries and respect their precedence; new entries use default fallback precedence unless `--override-reuse` selects `precedence = "override"`.
- Read existing `.reuse/dep5` files, and when edits would require both `.reuse/dep5` and `REUSE.toml`, offer conversion to `REUSE.toml` with preview and confirmation, leaving files unchanged if semantics cannot be preserved.
- Preserve existing files on write failures. If a batch fails on one file, report the problem, continue with remaining selected files, and return an incomplete/non-zero result. Repeating an operation must not duplicate headers or entries.

## Selected-file licence detection (`licence detect`)

- `licencify licence detect <FILE>` inspects a single file and reports candidate licence text as evidence rather than a guarantee.
- Retain the Apache-2.0 rule requiring both an Apache-specific phrase and a version-specific phrase ([ADR 0003](0003-apache-detection-needs-both-phrases.md)).
- Proprietary notices are reported as `proprietary` (`LicenseRef-Proprietary`); `proprietary` (case-insensitive) is accepted on CLI inputs and `[default].licence` as an alias normalised to `LicenseRef-Proprietary` when writing config or files
  (bare `proprietary` is rejected in REUSE `SPDX-License-Identifier` fields). `Unlicense` stays distinct, and `UNLICENSED` is rejected as a Licencify input ([ADR 0001](0001-unlicense-and-proprietary.md)).
