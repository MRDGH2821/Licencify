# Migrate an old configuration

An unversioned file, or a file that still contains `[[subdirs]]`, `[scan]`, or `additional-licences`, stops the normal commands. Licencify prints a preview and tells you to run `licencify config migrate` before those commands continue. `config migrate` is the command that rewrites the file.

The rewrite sets `version = 1` and `licencify-version = 1`. `[[subdirs]]` becomes `[[annotations]]` path patterns. `licence = "proprietary"` becomes `LicenseRef-Proprietary`. Old `additional-licences` entries are folded into that version 1 document. Any rule whose meaning cannot be kept is printed as `cannot preserve`, and you edit that rule yourself.

## Preview the rewrite

`-n` or `--dry-run` prints the migrated document and writes nothing. `-y` or `--yes` writes the new document without a prompt. `--json` prints each file path and its unpreserved rules on standard output. A tree that is already version 1 prints `No configuration needs migration`.

```bash
licencify config migrate --dry-run
licencify config migrate --yes
```

Read the dry-run output before you pass `--yes`, especially when a file still has `[[subdirs]]` rules. Normal commands remain blocked on a legacy file until the migration has been written. A `version` or `licencify-version` other than 1 is an unsupported file, and migration does not invent a newer schema for it.
