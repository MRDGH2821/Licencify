# Configuration schema

The committed JSON Schema is `schema/config.json` in the repository. There is no `schema` command. `schema` exits 2 and prints that path. New configuration files start with a `#:schema` line that points at this document on GitHub.

A build that is not a release uses this URL:

```text
https://raw.githubusercontent.com/MRDGH2821/Licencify/main/schema/config.json
```

A release build sets `LICENCIFY_RELEASE_BUILD=1` and `LICENCIFY_RELEASE_TAG=vX.Y.Z`. The tag must match the package version, and `schema/config.json` must be present, or the compile stops. The release URL uses that tag in place of `main`.

## Version headers

Active Licencify files require `version = 1` and `licencify-version = 1`. A plain `REUSE.toml` requires `version = 1`. A `REUSE.toml` that contains `[annotations.licencify]` also requires `licencify-version = 1`. A value other than 1 stops the command and reports the unsupported version. Licencify checks the two version numbers separately.

## Tables and keys

`ignore-patterns` is a top-level array of root-relative gitignore patterns. `[default]` holds tool defaults: `licence`, `author`, `company`, `email`, `year`, `format`, `basename`, `update-readme`, and `update-manifest`. `[template]` holds `paths`.

`[[annotations]]` holds REUSE coverage. `[scan]`, `[[subdirs]]`, and `additional-licences` are not active keys. `config migrate` is the command that still reads them.

An annotation uses `path`, `precedence`, `SPDX-FileCopyrightText`, `SPDX-License-Identifier`, and `SPDX-FileComment`. Per-path Licencify settings live under `[annotations.licencify]`: `company`, `email`, `year`, `format`, `basename`, `update-readme`, and `update-manifest`. That table does not take `licence` or `author`. `precedence` is `closest`, `aggregate`, or `override`.

Multi-word Licencify keys use hyphens. Underscore spellings are rejected. Invalid TOML and invalid known values are errors. An unknown key produces a warning, and `--quiet` hides that warning. Layering and `config set` are described in [Nest configuration](../how-to/nested-configuration.md).
