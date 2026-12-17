# Decisions

Licencify records design choices as architecture decision records under `docs/adr` in the repository. Each file says what was chosen and why. This page links those files on the `main` branch. It does not repeat them.

[ADR 0020](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0020-keep-the-readme-small.md) keeps the project README short and puts this documentation in `docs/src`.

[ADR 0023](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0023-reuse-cli-commands-and-conventions.md) is the command contract.

[ADR 0024](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0024-reuse-config-schema-and-sync.md) is the configuration and synchronisation contract.

[ADR 0025](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0025-reuse-compliance-and-coverage.md) is the compliance contract.

[ADR 0026](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0026-templates-exceptions-manifests-and-readme.md) covers templates, the cache, manifests, and README updates.

| ADR                                                                                                                  | Decision                                            |
| -------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------- |
| [0001](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0001-unlicense-and-proprietary.md)                  | `Unlicense` and `proprietary` are different.        |
| [0002](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0002-release-binaries-named-licencify.md)           | Release binaries are named `licencify`.             |
| [0003](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0003-apache-detection-needs-both-phrases.md)        | Apache detection needs both phrases.                |
| [0004](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0004-cargo-audit-in-ci.md)                          | `cargo audit` runs in CI.                           |
| [0005](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0005-command-tests-cover-the-cli.md)                | Command tests cover the CLI.                        |
| [0006](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0006-readme-documents-the-cli.md)                   | Superseded by ADR 0020.                             |
| [0007](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0007-spdx-replaces-the-github-licence-api.md)       | SPDX replaces the GitHub licence API.               |
| [0008](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0008-bundled-templates-are-the-offline-fallback.md) | Bundled templates are the offline fallback.         |
| [0009](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0009-project-config-uses-the-prj-directory.md)      | Project configuration uses the PRJ directory.       |
| [0010](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0010-licence-text-follows-spdx-wording.md)          | Licence text follows SPDX wording.                  |
| [0011](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0011-readme-updates-are-opt-in.md)                  | Superseded by ADR 0021.                             |
| [0012](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0012-three-audit-findings-were-rejected.md)         | Three audit findings were rejected.                 |
| [0013](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0013-config-get-list-set.md)                        | `config` is `get`, `list`, and `set`.               |
| [0014](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0014-cache-update-and-fetch.md)                     | `cache` uses `update`, `fetch`, and a bare summary. |
| [0015](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0015-config-schema-is-a-cargo-example.md)           | A Cargo example writes `schema/config.json`.        |
| [0016](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0016-project-licences-are-applied.md)               | Superseded by ADR 0022.                             |
| [0017](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0017-primary-file-basename.md)                      | `basename` is `licence`, `license`, or `copying`.   |
| [0018](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0018-author-and-email-come-from-git.md)             | Git author and email need an explicit acceptance.   |
| [0019](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0019-standalone-reuse-workflow.md)                  | REUSE 3.3 is the standalone workflow.               |
| [0020](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0020-keep-the-readme-small.md)                      | Keep the README small.                              |
| [0021](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0021-readme-updates-require-an-explicit-request.md) | README edits require an explicit request.           |
| [0022](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0022-reuse-cli-and-config-redesign.md)              | Redesign the CLI and nested configuration.          |
| [0023](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0023-reuse-cli-commands-and-conventions.md)         | Command surface, flags, and exit codes.             |
| [0024](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0024-reuse-config-schema-and-sync.md)               | Configuration schema, nesting, and synchronisation. |
| [0025](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0025-reuse-compliance-and-coverage.md)              | Compliance, coverage, snippets, and detection.      |
| [0026](https://github.com/MRDGH2821/Licencify/blob/main/docs/adr/0026-templates-exceptions-manifests-and-readme.md)  | Templates, exceptions, manifests, and README rules. |
