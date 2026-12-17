# Annotate covered files

`licencify annotate` adds copyright and licence metadata to covered files. With no paths, it selects every covered file in the project. With one or more paths, it selects those files or directories.

The command shows the planned copyright and licence lines before it writes. `-n` or `--dry-run` stops after that preview. `-y` or `--yes` writes without asking, and a repeated run does not duplicate a header that is already present.

## Pass one licence expression

`--licence` (you can spell it `--license`) takes one SPDX expression. A second `--licence` flag is rejected, because Licencify does not infer `AND` or `OR` from a list of licences. Write the compound expression yourself when a file needs more than one licence, for example `--licence "MIT OR Apache-2.0"`.

`--author` sets the copyright holder. `--year` sets the year, and the default is the current year. `--copyright` sets the full SPDX copyright notice, which you need when a file already has a licence and still has no copyright holder.

## Choose where the metadata goes

`--style` accepts `auto`, `header`, `license-file`, or `reuse-toml`. The default is `auto`. Under `auto`, Licencify uses a comment header when the file format supports comments, and it uses an adjacent `.license` file when the format does not.

`header` writes an SPDX comment header. `license-file` writes the adjacent `.license` file. `reuse-toml` records an `[[annotations]]` entry in `REUSE.toml`.

## Keep or replace existing lines

The default leaves an existing licence declaration in place and reports the conflict. `--augment` adds the missing licence and keeps the copyright and licence lines already in the file. `--replace` replaces those lines, and the preview shows the old value and the new value.

`--augment` and `--replace` conflict, so you pass only one of them. `--override-reuse` writes new `REUSE.toml` entries with `precedence = "override"`. Without that flag, new entries use the usual precedence, and entries that are already in `REUSE.toml` keep the precedence they have. `annotate` does not update package manifests or the README.

```bash
licencify annotate src/lib.rs --licence MIT --author "Ada Lovelace" --yes
licencify annotate --style header --licence Apache-2.0 --author "Ada Lovelace" --year 2026 --yes
licencify annotate src --licence MIT --author "Ada Lovelace" --yes
```

Git `user.name` and `user.email` are suggestions. Licencify uses them as copyright metadata only after you accept that suggestion. It does not copy them into a file on its own.
