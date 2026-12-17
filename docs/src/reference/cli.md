# Command line

Running `licencify` with no subcommand prints top-level help, and that help includes examples you can copy. Global flags apply to every subcommand. Data, JSON, and SPDX reports go to standard output. Errors, warnings, prompts, and progress go to standard error. `NO_COLOR` turns off ANSI styling when it is set.

## Global flags

`-v` and `--verbose` report the source of each resolved setting and do not print the value. `-q` and `--quiet` hide warnings that are not errors, and the two flags conflict. `--no-input` never prompts, and `LICENCIFY_NO_INPUT=1` does the same. A missing required value then exits 2.

`--json` prints structured data on standard output. `-h` and `--help` print help for the current command. `-V` and `--version` print the version. `-y` and `--yes` are not global. They exist only on the commands listed below that change files.

## Exit status

The process exits 0 when the command succeeds. It exits 1 for compliance findings, drift, a partial failure, or another runtime error. It exits 2 for a usage error, including a removed command, or for missing input under `--no-input`. It exits 75 when an upstream request fails for a short time, including a timeout, a connection failure, or HTTP 408, 429, 500, 502, 503, or 504.

## Removed commands

The old command names are gone, and they have no aliases. Each one exits 2 and prints the name to use now. Pass the new command.

- `add` and `apply` tell you to use `init`.
- `update` tells you to use `annotate`.
- `scan` tells you to use `check`.
- Top-level `list`, `search`, and `detect` tell you to use `licence list`, `licence search`, and `licence detect`.
- `schema` tells you that the JSON Schema is `schema/config.json` and that there is no schema command.
- `config init` tells you to use `init`.
- `cache info` tells you to use `cache`.
- `cache fetch-all` tells you to use `cache fetch`.
- `--config-target` tells you to use `config set` with `--local`, `--global`, or `--annotation`.
- `-Y` tells you to use `-y` or `--yes`.

## init

`licencify init [PATH...]` creates the shared project configuration when it is absent, and it does not overwrite a shared file that already exists. It writes licence texts from `[default].licence` and from annotations. A single licence also gets a root notice. The task steps are in [Start a project](../how-to/init.md).

- `-n`, `--dry-run` prints the planned writes and does not change files.
- `-y`, `--yes` applies the plan without a prompt.
- `--update-readme` and `--no-update-readme` override `[default].update-readme`. They conflict.
- `--update-manifest` and `--no-update-manifest` override `[default].update-manifest`. They conflict.
- `init` does not accept `--licence`, `--author`, `--year`, or `--style`. Set the licence with `config set` or in the TOML file.

## annotate

`licencify annotate [PATH...]` adds copyright and licence metadata to covered files. With no paths, every covered file is in scope. The command previews the lines it will write. The task steps are in [Annotate files](../how-to/annotate.md).

- `--licence` (alias `--license`) takes one SPDX expression. A second flag is rejected.
- `-a`, `--author` sets the copyright holder.
- `--year` sets the year. The default is the current year.
- `--copyright` sets the full SPDX copyright notice.
- `--style` is `auto` (the default), `header`, `license-file`, or `reuse-toml`.
- `--augment` adds a missing licence and keeps existing copyright and licence lines.
- `--replace` replaces those lines and shows the old and new values in the preview.
- `--override-reuse` writes new `REUSE.toml` entries with `precedence = "override"`.
- `-n`, `--dry-run` and `-y`, `--yes` preview or apply. `--augment` and `--replace` conflict.

## check

`licencify check [PATH...]` is a read-only REUSE 3.3 compliance check, and it prints the REUSE version it checked. Omit the paths for the whole project. Passed paths make the scope explicit. Details are in [Check compliance](../how-to/check.md).

## report

`licencify report` writes an SPDX 2.3 tag-value report and does not modify the project. The report omits concluded licence fields. Details are in [Write an SPDX report](../how-to/report.md).

- `-o`, `--output FILE` writes the report to a file. The default is standard output.
- `--creator-person NAME` and `--creator-organization NAME` add Creator lines.

## sync

`licencify sync` copies REUSE declarations from `licencify.toml` into `REUSE.toml` in the covered directory. `[default]` is not copied as a blanket rule. Details are in [Synchronise REUSE.toml](../how-to/sync.md).

- `-n`, `--dry-run` prints the plan and writes nothing.
- `-y`, `--yes` applies the plan without a prompt.

## licence

`licence` (alias `license`) discovers SPDX licences and exceptions, and it can write licence texts under `LICENSES/`.

- `licence list` prints SPDX licences. `--osi-only` and `--fsf-only` filter the list. `-l`, `--limit N` stops after N rows. `--exceptions` lists exceptions.
- `licence search QUERY` searches names and identifiers, with the same filters and `--limit`.
- `licence show ID` prints the identifier and name. `--exceptions` selects an exception identifier.
- `licence add ID...` writes `LICENSES/<ID>.<ext>`. `--year`, `--author`, `--company`, and `--email` fill the template. `--format` is `txt` (the default), `html`, or `md`. `-n` or `--dry-run` previews the planned files without writing (conflicts with `--yes`). `-y` or `--yes` writes without prompting.
- `licence detect [FILE]` reports candidate licence text in one file. The result is evidence, not a guarantee. `--exceptions` includes exception text. `proprietary` in the input is the alias for `LicenseRef-Proprietary`. `UNLICENSED` is rejected. `Unlicense` stays a separate licence.

## readme

`readme check` and `readme update` compare the Markdown README with the project licences. The command does not create a README that is missing. Flag details are on the [README command](readme.md) page.

## cache

`cache` prints the user-level SPDX cache directory, the file count, and the size in bytes. `cache update`, `cache fetch`, and `cache clear` manage that directory. Flag details are on the [SPDX cache](cache.md) page. `cache info` and `cache fetch-all` exit 2.

## config

`config get`, `config list`, and `config set` read and write version 1 configuration. `config migrate` converts an unversioned file or a file that still has `[[subdirs]]`. Assignments and layer rules are in [Nest configuration](../how-to/nested-configuration.md). The file shape is in [Configuration schema](schema.md). The migration preview is in [Migrate configuration](../how-to/migrate.md).

- `config get KEY` prints one effective value. `--path` focuses `[[annotations]]` on a project-relative file.
- `config list` prints loaded files and effective values, with the same `--path`.
- `config set KEY=VALUE` writes one TOML assignment. `--local` and `--global` pick the file. `--annotation PATH-PATTERN` writes `[annotations.licencify]`.
- `config migrate` accepts `-n`, `--dry-run` and `-y`, `--yes`. Those two flags conflict.
