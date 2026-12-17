# Architecture decision records

Decisions live here. Each file says what was chosen and why. The target REUSE 3.3 behaviour and CLI/configuration design are recorded across [ADR 0022](0022-reuse-cli-and-config-redesign.md)–[ADR 0026](0026-templates-exceptions-manifests-and-readme.md).

| ADR                                                        | Decision                                                                              |
| ---------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| [0001](0001-unlicense-and-proprietary.md)                  | `Unlicense` and `proprietary` are different (`LicenseRef-Proprietary`); amended 0022. |
| [0002](0002-release-binaries-named-licencify.md)           | Release binaries are named `licencify`.                                               |
| [0003](0003-apache-detection-needs-both-phrases.md)        | Apache detection needs an Apache phrase and a version phrase.                         |
| [0004](0004-cargo-audit-in-ci.md)                          | `cargo audit` runs before release.                                                    |
| [0005](0005-command-tests-cover-the-cli.md)                | Command tests cover the CLI; amended by ADR 0022.                                     |
| [0006](0006-readme-documents-the-cli.md)                   | README command documentation; superseded by ADR 0020.                                 |
| [0007](0007-spdx-replaces-the-github-licence-api.md)       | SPDX replaces the GitHub licence API.                                                 |
| [0008](0008-bundled-templates-are-the-offline-fallback.md) | Bundled templates are the offline fallback; amended by ADR 0022.                      |
| [0009](0009-project-config-uses-the-prj-directory.md)      | Project config uses the PRJ directory; amended by ADR 0022.                           |
| [0010](0010-licence-text-follows-spdx-wording.md)          | Licence text follows SPDX wording.                                                    |
| [0011](0011-readme-updates-are-opt-in.md)                  | README updates are opt-in; superseded by ADR 0021.                                    |
| [0012](0012-three-audit-findings-were-rejected.md)         | Three audit findings were rejected; amended by ADR 0022.                              |
| [0013](0013-config-get-list-set.md)                        | `init` is a root command. `config` is `get`, `list`, `set`; amended 0022.             |
| [0014](0014-cache-update-and-fetch.md)                     | `cache` uses `update`, `fetch`, and bare summary; amended by ADR 0022.                |
| [0015](0015-config-schema-is-a-cargo-example.md)           | Cargo example writes `schema/config.json`; amended by ADR 0022.                       |
| [0016](0016-project-licences-are-applied.md)               | `apply` creates/replaces project licence; superseded by ADR 0022.                     |
| [0017](0017-primary-file-basename.md)                      | `basename` is `licence`, `license`, or `copying`; amended by ADR 0022.                |
| [0018](0018-author-and-email-come-from-git.md)             | Git author/email requires explicit acceptance; amended by ADR 0022.                   |
| [0019](0019-standalone-reuse-workflow.md)                  | REUSE 3.3 is the default target for the standalone CLI.                               |
| [0020](0020-keep-the-readme-small.md)                      | Keep the README small and put documentation in `docs/src`.                            |
| [0021](0021-readme-updates-require-an-explicit-request.md) | README edits require an explicit request.                                             |
| [0022](0022-reuse-cli-and-config-redesign.md)              | REUSE 3.3 CLI, nested config, and `licencify.toml` redesign.                          |
| [0023](0023-reuse-cli-commands-and-conventions.md)         | REUSE CLI command surface, flags, exit codes, and stream rules.                       |
| [0024](0024-reuse-config-schema-and-sync.md)               | REUSE config schema, nesting, precedence, migration, and `REUSE.toml` sync.           |
| [0025](0025-reuse-compliance-and-coverage.md)              | REUSE compliance checking, coverage, ignores, snippets, and detection.                |
| [0026](0026-templates-exceptions-manifests-and-readme.md)  | Templates, SPDX exceptions, cache, manifests, and README rules.                       |

0001 records the proprietary plan. 0007 records the first CLI design and the SPDX analysis. 0008 records the remaining-features plan.
