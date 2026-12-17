# REUSE 3.3 and Licencify

Licencify implements the [REUSE 3.3](https://reuse.software/spec-3.3/) workflow. Under REUSE, every covered file in a repository must carry clear copyright and licensing information, and every referenced licence text must live in `LICENSES/<ID>.txt` (or `.html` / `.md` when configured).

## Three ways to cover a file

REUSE supports three ways to attach metadata to a file, and `licencify annotate --style` exposes all three:

1. **Comment headers (`header`):** `SPDX-FileCopyrightText` and `SPDX-License-Identifier` lines inside the file itself. This is the default under `--style auto` when the file format supports comments.
2. **Sidecar files (`license-file`):** An adjacent `<filename>.license` file holding the same SPDX lines. Under `--style auto`, Licencify chooses this for binary or comment-free formats.
3. **Bulk annotations (`reuse-toml`):** `[[annotations]]` entries in `REUSE.toml` that match path globs. This keeps generated files, assets, or third-party directories clean without modifying them.

## Why init, annotate, sync, and check are separate

Licencify separates project setup, file annotation, `REUSE.toml` synchronisation, and compliance checking so no single command surprises you with unwanted edits:

- `init` creates shared project configuration and writes the licence text files (and a single-licence root notice). It does not rewrite your source files.
- `annotate` writes copyright and licence metadata to covered files, previewing every change first.
- `sync` copies REUSE declarations stored in `licencify.toml` into `REUSE.toml` so external REUSE tools see the exact same rules.
- `check` is strictly read-only. It validates the whole project (or selected paths) and reports missing coverage, missing licence files, or unsynchronised `licencify.toml` declarations.
