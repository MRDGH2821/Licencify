# Templates, SPDX exceptions, cache, manifests, and README rules

This ADR records the consolidated rules for licence/exception texts, custom templates, the user-level SPDX cache, package manifests, proprietary notices, and README updates (amending [ADR 0014](0014-cache-update-and-fetch.md)).

## Licence texts, exceptions, and templates

- Required plain-text licence and exception files live in `LICENSES/`. Single-licence projects also retain or create a conventional root licence file (`LICENCE`, `LICENSE`, or `COPYING` per `basename` or locale fallback); multi-licence projects do not auto-select a root licence and offer to move existing root texts into `LICENSES/` after identifying terms and previewing.
- Preserve existing licence files by default; report mismatches and ask how to classify uncertain text. Report unused files in `LICENSES/` with suggested fixes; automatic deletion of `LICENSES/` files is out of scope for the initial release.
- Fill template variables (`year`, `author`, `company`, `email`, `date`) and recognised SPDX placeholders in both root and `LICENSES/` files without erasing unknown placeholders. Standard SPDX text and customised terms differ: changed terms require a `LicenseRef-...` identifier (`LicenseRef-Proprietary` for Licencify's proprietary notice).
- When an `[[annotations]]` rule applies, `{{ author }}` resolves from `[default].author`, CLI `--author`, or Git (falling back to stripping an optional leading year/copyright prefix from `SPDX-FileCopyrightText`).
- Bundled and custom templates use identifier-based capitalisation and hyphenation (`Apache-2.0.tera`, `LicenseRef-Proprietary.tera`; HTML uses `.html.tera`). Recognise legacy `proprietary.tera`/`proprietary.html.tera` and lowercase custom templates matching a known SPDX ID, and offer an interactive preview-and-rename (stopping with rename instructions in non-interactive runs).
- Embed `data/exceptions.json` alongside `data/licenses.json` for offline exception validation and metadata; refresh both on `cache update`, fetch/cache `<exception-id>.json` from the same SPDX base URL in `SPDX-Cache/` (`cache fetch` covers both), and resolve exception texts with the same source order as licences.
- Template source order is: project templates (`${PRJ_CONFIG_HOME:-$PRJ_ROOT/.config}/licencify/templates/`), global templates (`$XDG_CONFIG_HOME/licencify/templates/`), configured `[template] paths`, cached SPDX detail, fetched SPDX detail, then bundled fallback. Existing custom templates that cannot be read or rendered fail immediately rather than falling through.
- Identify deprecated SPDX identifiers with a warning and tool-compatibility finding (suggesting a current replacement when identifiable without auto-replacing).
- Root files default to plain text (`txt`) and support `html` and `md` (converting rendered HTML to Markdown only when visible wording is preserved; otherwise warn and fall back to `.txt`, failing if no plain-text source exists). `LICENSES/` files remain plain text.

## User-level SPDX cache

- Use one user-level directory (`${XDG_CACHE_HOME:-$HOME/.cache}/licencify/SPDX-Cache/` or platform equivalent) shared across projects, with no automatic time-based expiry. Warn on unreadable/invalid cached indexes before falling back to embedded data.
- If a fetch succeeds but caching fails, warn and use the fetched text for the current operation. `cache clear` removes only Licencify's `SPDX-Cache/`, never project files, configuration, or custom templates, after showing its location and requesting confirmation (or `-y`/`--yes`).

## Manifest integration and README updates

- Retain `Cargo.toml`, `package.json`, and `pyproject.toml` updates, off by default and enabled together via `init --update-manifest` or `update-manifest = true`. Malformed or failed manifests report their path and an incomplete result.
- If a package contains files under different licences, ask for the correct package-level licence expression instead of guessing. Allow manifest updates without writing licence files; fail rather than writing a broken notice reference.
- For proprietary packages (`LicenseRef-Proprietary`), manifest paths prefer the conventional root primary file (`LICENCE.*` / `LICENSE.*` / `COPYING.*`) when present and fall back to `LICENSES/LicenseRef-Proprietary.txt` when only `LICENSES/` exists:
  Cargo sets `publish = false`, removes stale `license`, and sets `license-file`; npm sets `private = true` and `license = "SEE LICENSE IN <filename>"` (never writing `LicenseRef` into npm's `license` field);
  Python removes stale `project.license`, records `license-files`, and warns that private publication is controlled separately. Switching back to an SPDX licence keeps Cargo `publish = false` and npm `private = true` with a warning.
- README edits happen only on explicit request (`readme update [PATH]` or `init --update-readme`), supporting Markdown only in the initial release, preserving handwritten text, warning on stale manual references, adding a badge/section if missing
  (linking to the root file when single-licence, `LICENSES/<ID>.txt` otherwise, or `LICENSES/` / listed licences when multi-licence), and reporting cleanly without creating a missing README or dead `./LICENCE` link when no project-wide expression applies. `readme check [PATH]` reports drift and exits `1` when drift is found.
