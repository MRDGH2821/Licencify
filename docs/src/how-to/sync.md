# Synchronise REUSE.toml

Synchronisation copies REUSE declarations from `licencify.toml` into `REUSE.toml`. External REUSE tools then see the same coverage that Licencify stored in its own file. `licencify sync` does this when you ask. `init` and `annotate` can show the same preview when they are already writing project files.

`[default]` is a set of tool defaults for `init` and `annotate`. It is not copied as a blanket `path = "**"` rule. Only `[[annotations]]` entries that carry REUSE keys are candidates. The destination is `REUSE.toml` in the covered directory. A file under `.config/` is not that destination.

## Preview before writing

`-n` or `--dry-run` prints the planned `REUSE.toml` text and writes nothing. `-y` or `--yes` applies that plan without a prompt. `--json` prints the plan as JSON on standard output, and warnings stay on standard error.

```bash
licencify sync
licencify sync --dry-run
licencify sync --yes
```

## Leave conflicts for a person

When `licencify.toml` and `REUSE.toml` in the same directory disagree, Licencify reports the conflict and leaves the unsafe merge unchanged. Declarations that do not conflict can be combined, and existing REUSE precedence stays as it was. `check` treats declarations that are still only in `licencify.toml` as missing REUSE information, so a clean result waits until this command has written them.
