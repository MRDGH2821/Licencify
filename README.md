# Licencify

[![Copier](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/copier-org/copier/refs/heads/master/img/badge/black-badge.json)](https://github.com/copier-org/copier)

A CLI tool to add open-source licences to your projects. Fetches licence templates from the SPDX index, renders them with your details, and writes them to `LICENCE` or `LICENSE`.

## Contributing

See [CONTRIBUTING.md](./CONTRIBUTING.md) for setup, checks, and the contribution workflow.

## Install

### From source

```bash
git clone https://github.com/MRDGH2821/Licencify
cd Licencify
cargo build --release
# Binary at ./target/release/licencify
```

### With Cargo

```bash
cargo install --git https://github.com/MRDGH2821/Licencify
```

### Verify a GitHub release

Tag releases publish `packslip.sigstore.json` alongside the platform binaries
and checksums. Install [packslip](https://packslip.dev/docs/getting-started/)
with `mise use -g github:jdx/packslip`, then download the bundle and the
binary you intend to run from the same release:

```bash
packslip verify packslip.sigstore.json \
  --identity-prefix https://github.com/MRDGH2821/Licencify/ \
  --issuer https://token.actions.githubusercontent.com \
  --artifact licencify-x86_64-unknown-linux-gnu
```

Replace the artifact filename for your platform. Verification checks the
workflow identity and the downloaded binary's signed digest; inspecting a
bundle with `packslip show` alone does not verify it. Windows GNU, GNU LLVM,
ARM hard-float, and NEON binaries are selectable variants; their default
counterparts remain unqualified.

## Development

Install [mise](https://mise.jdx.dev/), then run `mise install` in the repository to install the pinned Rust toolchain, `cargo-audit`, and `mr-boxington`.
Use `mise run audit` from the repository root to run `cargo audit`; CI continues to run the configured audit job.
Use `mise exec -- cargo build` or `mise exec -- cargo test` to build or test with project-scoped `mbx` wrapping; its optional `scheduler.tests` setting remains disabled.
To undo this setup, remove the Rust, `cargo:cargo-audit`, and `mr-boxington` entries from `mise.toml` and the corresponding entries from `mise.lock` if generated; removing the Rust entry also removes its `mr_boxington` option.

## Quick start

```bash
# Create the shared project config and licence files
licencify init

# Add an MIT licence file under LICENSES/
licencify licence add MIT --author "Jane Doe" --year 2025 -y

# List and search the SPDX catalogue
licencify licence list --limit 20
licencify licence search bsd

# Detect licence text in a file
licencify licence detect

# Check REUSE 3.3 compliance
licencify check
```

`--verbose` and `--quiet` are global and cannot be combined.
`--no-input`, or `LICENCIFY_NO_INPUT=1`, skips prompts and exits 2 when a required value is missing.
`--json` prints data on stdout and leaves warnings and progress on stderr.
Exit status is 0 for success, 1 for a compliance or runtime failure, 2 for usage or missing input, and 75 when an upstream service is temporarily unavailable.
`NO_COLOR` turns off ANSI styling.
`-y` and `--yes` skip confirmation prompts. `-Y` exits 2.

These commands were removed and exit 2 with the replacement name: `add`, `apply`, `update`, `scan`, `schema`, top-level `list`, `search`, and `detect`, `cache info`, `cache fetch-all`, `config init`, and `--config-target`.

## Commands

`licencify --help` lists the current commands:

- `init` creates the shared project config and licence files.
- `licence` (alias `license`) lists, searches, shows, adds, and detects licences.
- `check` checks REUSE 3.3 compliance and does not write files.
- `annotate` adds copyright and licence metadata to covered files.
- `sync` copies REUSE declarations from `licencify.toml` into `REUSE.toml`.
- `readme` checks or updates the Markdown README licence section.
- `report` writes an SPDX 2.3 tag-value report.
- `cache` manages the global SPDX detail cache.
- `config` gets, lists, sets, and migrates configuration.

```bash
licencify init --dry-run
licencify init src --update-manifest
licencify init --update-readme --yes
licencify licence add MIT --author "Ada Lovelace" --year 2026
licencify licence show MIT
licencify config get licence
```

`licence add` writes `LICENSES/<id>.<ext>`. `--year` and `--format` are long options.
A single configured licence can also place a root notice. Several licences use an SPDX expression such as `MIT AND Apache-2.0` and skip the root notice.

`check` replaces the removed `scan` command.

## Configuration

Shared project config lives at `${PRJ_CONFIG_HOME:-$PRJ_ROOT/.config}/licencify/config.toml`.
Local overrides live in the adjacent `config.local.toml`.
Global defaults live at `$XDG_CONFIG_HOME/licencify/config.toml`, or the platform config directory.

`PRJ_ROOT` may select an absolute root containing the current directory. Otherwise Licencify uses the Git worktree root, the highest ancestor with a shared config, or the current directory. Root-level `.licencify.toml` and `licencify.toml` are not loaded as the active project config.

Active files use `version = 1` and `licencify-version = 1`. `[default].licence` is an SPDX expression. `config set` writes typed values with `--local`, `--global`, or `--annotation`.

```bash
licencify config get licence
licencify config list
licencify config set update-manifest=false
licencify config migrate
```

`[[subdirs]]`, `[scan]`, and `additional-licences` are not active fields. `config migrate` still reads those legacy keys and converts what it can into version 1 annotations and `ignore-patterns`. Run `licencify config migrate` before other commands when a file still contains them. The JSON Schema is `schema/config.json`. There is no `schema` command.

## Licence templates

Licencify ships with 14 built-in template pairs (plain text + HTML); Markdown is converted from HTML:

| SPDX ID         | Licence                      |
| --------------- | ---------------------------- |
| `mit`           | MIT License                  |
| `apache-2.0`    | Apache License 2.0           |
| `gpl-3.0-only`  | GNU GPL v3                   |
| `gpl-2.0-only`  | GNU GPL v2                   |
| `agpl-3.0-only` | GNU AGPL v3                  |
| `lgpl-3.0-only` | GNU LGPL v3                  |
| `bsd-2-clause`  | BSD 2-Clause                 |
| `bsd-3-clause`  | BSD 3-Clause                 |
| `mpl-2.0`       | Mozilla Public License 2.0   |
| `unlicense`     | The Unlicense                |
| `cc0-1.0`       | Creative Commons Zero 1.0    |
| `isc`           | ISC License                  |
| `wtfpl`         | Do What The Fuck You Want To |
| `proprietary`   | Proprietary (UNLICENSED)     |

Templates use the [Tera](https://tera.netlify.app/) templating engine with these placeholders:

- `{{ year }}` — copyright year
- `{{ author }}` — copyright holder name
- `{{ company }}` — company name (defaults to author)
- `{{ email }}` — contact email
- `{{ date }}` — current date (ISO 8601)

SPDX-style `<year>`, `<author>`, and `<copyright holders>` placeholders are also supported in both raw and HTML-encoded (`&lt;year&gt;`) forms.

### Custom templates

Add custom template paths in your config:

```toml
[template]
paths = ["/path/to/my/templates"]
```

Project templates in `${PRJ_CONFIG_HOME:-$PRJ_ROOT/.config}/licencify/templates/` take precedence over global templates in `$XDG_CONFIG_HOME/licencify/templates/`, followed by cached/fetched SPDX details and bundled templates. Use `<spdx-id>.tera` for text and `<spdx-id>.html.tera` for HTML or Markdown.

### SPDX API fallback

When no higher-priority custom template exists, Licencify uses cached SPDX detail or fetches it on a cache miss, then falls back to a bundled template. Responses use the global `${XDG_CACHE_HOME:-$HOME/.cache}/licencify/SPDX-Cache/` directory. Cached detail avoids a network request. If no HTML source is available for `html` or `md`, Licencify warns and writes text with a `.txt` extension instead.

### Template cache

`licencify cache` prints the cache directory, file count, and size. `cache update` refreshes `licenses.json`. `cache fetch` downloads uncached detail JSON. `cache clear` removes cached SPDX details. `cache info` and `cache fetch-all` exit 2.

## Licence

Licencify is released under the [MIT licence](./LICENCE).
