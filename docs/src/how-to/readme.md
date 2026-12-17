# Keep your README licence section in sync

Licencify can check and update the licence badge and licence section in an existing Markdown README without touching the rest of the file. It never creates a README if one is missing.

## Check for drift

Run `licencify readme check` to verify that the managed licence section matches your project licences. The command exits 0 when the README is up to date and exits 1 when it has drifted.

```bash
licencify readme check
licencify readme check README.md --json
```

Pass `--json` in CI scripts to inspect `path`, `drift`, `changed`, and `dry_run`.

## Update the managed section

Preview the planned badge and section with `--dry-run`, then apply it with `--yes`:

```bash
licencify readme update --dry-run
licencify readme update --yes
```

You can also update the README as part of `init` by passing `licencify init --update-readme --yes`, or by setting `update-readme = true` in `[default]`. Handwritten text outside the managed block is preserved.
