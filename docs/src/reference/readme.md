# README command

`licencify readme` checks or updates the licence badge and the licence section in a Markdown README. The edit is off unless you run `readme update` or `init --update-readme`. Handwritten text outside the managed block stays in the file. A missing README is reported and is not created, so the command never adds a link to a file that is not there.

The search order is `README.md`, `README.markdown`, `README.rst`, `README.txt`, `README`, `Readme.md`, then `readme.md`. The first name that exists is the candidate. When that file is not Markdown, the command reports `No Markdown README found.` and does not look at a later name. An explicit path that does not exist is an error. An explicit path that is not Markdown is an error.

## readme check

`licencify readme check [PATH]` reports whether the managed licence section is out of date. Drift exits 1. A README that already matches the project licences exits 0 and prints that the file is up to date. `--json` prints `path`, `drift`, `changed`, and `dry_run` on standard output.

```bash
licencify readme check
licencify readme check README.md --json
```

## readme update

`licencify readme update [PATH]` writes the badge and the licence section after a confirmation prompt. `-n` or `--dry-run` prints the planned change and does not write the file. `-y` or `--yes` applies the change without a prompt. Declining the prompt leaves the README unchanged.

A project with one licence links the badge and the section to the root notice when that file exists, and to `LICENSES/<ID>.txt` when the root notice does not. When neither file exists, the section names the SPDX identifier and does not add a file link.

A project with more than one licence says so in the managed section. If `LICENSES/` exists, the section links that directory and lists each `LICENSES/<ID>.txt` that is present. A stale handwritten link to a different primary file produces a warning on standard error.

```bash
licencify readme update --dry-run
licencify readme update --yes
```
