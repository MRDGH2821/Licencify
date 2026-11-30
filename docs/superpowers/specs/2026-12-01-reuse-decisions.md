# REUSE and CLI redesign decisions

Status: discussion in progress, recorded on 2026-12-01. These decisions describe intended behaviour, not implemented features. Review of the existing product spec is incomplete. Where this record conflicts with the older product spec or ADRs, these later decisions describe the current direction.

## Product scope

- Licencify will support the full REUSE 3.3 compliance workflow by default as a standalone Rust CLI, without requiring Python or the REUSE tool. The specification is the primary compliance target; the REUSE tool is a compatibility reference. Report known differences.
- Retain open-source licence discovery, custom templates, offline support, manifest updates, and proprietary notices. A `proprietary` selection uses `LicenseRef-Proprietary` for REUSE and the existing notice by default; users can supply other terms.
- Keep `Unlicense` distinct from `proprietary`. Accept the existing Unlicense aliases and reject `UNLICENSED` as a Licencify input.
- Provide a read-only REUSE check and an SPDX 2.3 tag-value report. Report the checked REUSE version. Do not make a licence conclusion by default. The report goes to standard output by default and can be saved to a file.
- Read and check existing REUSE snippet information. Creating or editing snippets remains undecided.
- Support Git, Mercurial, Fossil, Jujutsu, and Pijul, potentially in stages. Distinguish a project with no version-control system from one whose ignore rules cannot be read. Do not claim a full result when required ignore rules cannot be applied.

## Coverage and metadata

- Let users choose headers, adjacent `.license` files, or `REUSE.toml`. By default, use comments where possible and a `.license` file for uncommentable files.
- Select all REUSE covered files by default; allow specific files or directories. Show the planned changes, including the copyright and licence information for each affected file, and confirm before writing. Provide a preview-only mode and an explicit option for scripts to proceed without confirmation.
- Preserve existing licence declarations by default and report conflicts. Allow explicit actions to add to or replace a declaration. A replacement preview shows old and new values. Do not infer `AND` or `OR` from a list of licences; require the correct SPDX expression for multiple licences applying to the same file.
- Preserve an existing copyright notice when adding a missing licence. For a file with a licence but no copyright notice, leave it unchanged and request the correct holder. For selected files missing both, use the copyright holder and licence supplied by the user. Suggest Git name and email when
  available, but require acceptance or an explicit choice before using them as copyright information. Email is optional; suggest the current year when none is supplied. The company defaults to the author.
- Read existing `REUSE.toml` entries and respect their precedence. Preserve existing entries when editing and report conflicts. New entries use the normal fallback precedence by default; overriding file information requires an explicit choice.
- Read existing `.reuse/dep5`, but use `REUSE.toml` for new project-wide entries. When both would be needed, offer conversion with a preview and confirmation. Leave files unchanged if the conversion cannot preserve their meaning.
- Preserve files when a write fails. If a batch cannot safely update a file, report the problem, continue with the other selected files, and report an incomplete result. Repeating the same operation must not introduce duplicate information or unnecessary changes.
- If required information or confirmation is unavailable in a non-interactive run, stop the affected operation and explain what is needed. Report remaining compliance problems rather than presenting a successful write as full compliance.

## Licence texts and templates

- Put the required plain-text licence and exception files in `LICENSES/`. For one licence, retain or create a conventional root licence file as well. For multiple licences, offer to move existing licence texts into `LICENSES/` after identifying their terms and showing the proposed move. Do not choose a root licence automatically for a project with different licences across files.
- Preserve existing licence files by default. Report mismatches and ask how to classify uncertain text. Report unused files in `LICENSES/` and suggest fixes; do not move or delete them automatically. Automatic licence-file removal is out of scope for the initial release.
- Fill applicable template values in both root and `LICENSES/` files. This supersedes the earlier proposal to leave SPDX placeholders unfilled. Standard SPDX text and a customisation of its terms are different: changed terms require a custom `LicenseRef-...` identifier.
- Support custom licence texts supplied from local files or Licencify templates. Use `LicenseRef-...` for custom terms, and report when the required text is unavailable. `LicenseRef-Proprietary` is the identifier for Licencify's proprietary selection.
- Use identifier-based capitalisation and hyphenation for bundled and custom template filenames, such as `Apache-2.0.tera` and `LicenseRef-Proprietary.tera`; HTML templates use `.html.tera`. Recognise existing `proprietary.tera` during migration and tell the user to rename it. Whether Licencify renames it remains open.
- Keep template values `year`, `author`, `company`, `email`, and `date`. Fill recognised SPDX placeholders; do not silently erase unknown ones. Custom template source order is project, global, cached SPDX detail, fetched SPDX detail, then bundled fallback. An existing custom template that cannot be read or rendered is an error, not a reason to silently select another source.
- Keep plain text as the default root-file format; allow HTML and Markdown there. Convert rendered HTML to Markdown only when visible wording is preserved. If an HTML source is unavailable, warn and fall back to a `.txt` file; fail if no plain-text source exists. `LICENSES/` files remain plain text.
- Use the existing common licence templates as an offline fallback and fetch other SPDX texts when needed. Obtain SPDX exception texts as required. A failed fetch may use a suitable bundled text; otherwise report the missing text. Review bundled text against the selected wording policy before implementation.
- Identify deprecated SPDX identifiers. Follow the REUSE tool's approach: permit a valid deprecated identifier, warn, and report the tool-compatibility finding. Suggest a suitable current identifier when identifiable; do not replace it automatically.

## CLI direction

Redesign the entire CLI around user jobs. The following names are an accepted starting point, not a completed interface design:

| Command                                 | Intended job                                                                                                                                                                                         |
| --------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `init`                                  | Guide setup: choose a licence and copyright holder, select files, preview, and apply. Accept required choices for non-interactive use and preserve existing configuration unless explicitly changed. |
| `annotate`                              | Add, explicitly augment, or explicitly replace copyright and licence information for selected files.                                                                                                 |
| `check`                                 | Check REUSE information with behaviour modelled on `reuse lint`. Support whole-project and selected-file checks, human-readable and JSON output, and a failure status for findings in scope.         |
| `report`                                | Produce an SPDX tag-value report.                                                                                                                                                                    |
| `licence list`, `search`, `show`, `add` | Discover and inspect licences or add a licence text. `add` does not assign a licence to files and may leave an unused text until files refer to it.                                                  |
| `config`                                | View and change configuration. Retain `get`, `list`, and `set`; one `set` assignment uses a TOML value.                                                                                              |
| `cache`                                 | Manage SPDX data.                                                                                                                                                                                    |

Remove the old scan behaviour. `check` follows the REUSE tool's check behaviour rather than combining it with README claims or licence-text detection. The earlier proposal to include both in `check` is superseded. How to expose README drift and missing information remains open; detecting existing
licence texts was previously retained as a capability, but its command and scope require reconciliation with removal of scan behaviour.

Configuration will provide `ignore-patterns` using gitignore syntax, relative to the project root. `check` excludes matching files. If those patterns exclude covered files, report a filtered check rather than claiming whole-project REUSE compliance. A negated pattern cannot re-include a file ignored by version control. Selected-file checks must also make their limited scope clear.

Existing commands and options may be renamed or removed. Explain incompatible changes and provide migration guidance. Decide temporary aliases after the new interfaces are designed. Running `licencify` without a command shows help. Keep release binaries named `licencify`, and test the behaviour of user-facing commands.

## Configuration and schema

- Retain the project configuration directory and the `PRJ_CONFIG_HOME` override. Resolve the project root from an absolute `PRJ_ROOT`, then a supported version-control root, then the highest ancestor with Licencify project configuration, then the current directory. Reject a current directory outside explicit `PRJ_ROOT`.
- Retain global, shared project, and optional local project configuration layers. Explicit CLI values take priority for the current run. Save SPDX expressions for later use. Preserve existing configuration and ask for missing file assignments or expressions rather than guessing from old multiple-licence lists.
- Use hyphens in Licencify's multiword configuration keys. Use REUSE-defined names in `REUSE.toml`. Replace the old component-prefix matching for Licencify configuration paths with the REUSE tool's pattern rules, including `*` and `**`. Migration of existing `[[subdirs]]` entries remains open.
- Retain the conventional root filename `basename` choices and locale fallback. Retain typed TOML values for `config set`, and do not add a schema-generation CLI command.
- Generate the schema from Rust configuration using the existing Cargo example. Keep the committed schema and drift test, and add focused checks for important configuration behaviour. Released builds use the schema at their matching Git tag; development builds use `main`. The release process
  explicitly marks release builds and provides the tag, and must ensure the matching schema is present.
- Retain `cache update` for the SPDX index, `cache fetch` for uncached details, and the bare `cache` summary. How exception texts appear in the cache remains open.

## Documentation and retained decisions

- Keep the README small. A quickstart of fewer than 15 lines may remain there; otherwise put it in `docs/src`. Other Licencify documentation belongs under `docs/src` as Markdown. A documentation generator can be added later.
- Edit a user's README only on an explicit request. Licencify may report missing or out-of-date licence information without editing it. Keep manifest updates available when requested; do not write misleading metadata if selected terms cannot be represented safely.
- Retain SPDX as the licence discovery source instead of the GitHub Licences API. Keep offline listing and search with OSI and FSF filters, and a listing limit. Retain the Apache-2.0 detection rule requiring both Apache-specific and version-specific evidence wherever licence-text detection is offered.
- Retain `cargo audit` in CI and the local equivalent, and retain the existing `Runner` interface for testing Git author lookup for now.

## Remaining work

- Continue the existing product-spec review one decision at a time; the last accepted decision was the three configuration layers. Review overlapping path-pattern precedence, configuration migration and saving, and remaining spec sections.
- Resolve the CLI interfaces, old command aliases, licence-text detection versus removal of old scan behaviour, README drift reporting, and how `ignore-patterns` exclusions are explained.
- Resolve template migration, exception text sources and caching, nested version-control roots, selected-file check semantics, and release/development schema build details.
- Reconcile the older product spec, implementation plan, and affected ADRs with the completed decisions. Do not treat this discussion record as a finished implementation spec.
