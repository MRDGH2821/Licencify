# Start a project with init

`licencify init` prepares a project for REUSE. It creates the shared configuration when that file is missing, and it does not replace a shared file that already exists. It then writes licence texts from the effective configuration, and it can preview a synchronisation into `REUSE.toml`.

Paths after the command name limit the setup to those files or directories. Omit the paths when you want the whole project. `-n` or `--dry-run` prints the planned writes and does not change files. `-y` or `--yes` applies the plan without a confirmation prompt.

## Choose what init writes

The licence expression comes from `[default].licence` and from `[[annotations]]` in the project files. `init` does not take `--licence` or `--author` on the command line. Set those values with `config set`, or edit the TOML, before you rely on `init` to write texts.

A single licence also gets a root notice. The basename is `licence`, `license`, or `copying`, taken from `[default].basename` when that key is set. Several licences belong in one SPDX expression such as `MIT AND Apache-2.0`, and `init` does not choose a root notice for that project.

```bash
licencify init --dry-run
licencify init --yes
```

## Leave the README and manifests alone

README edits and package manifest edits stay off unless you pass a flag or the configuration already enables them. `--update-readme` and `--no-update-readme` override `[default].update-readme`. `--update-manifest` and `--no-update-manifest` override `[default].update-manifest`, and each pair conflicts, so you pass only one side.

```bash
licencify init --update-readme --yes
licencify init src --update-manifest
```

## Keep existing declarations

When a covered file already has a declaration that disagrees with the new selection, `init` leaves that file unchanged. The warning tells you to run `licencify annotate --augment` or `licencify annotate --replace`. `init` can still synchronise non-conflicting REUSE declarations into `REUSE.toml` in the covered directory, which is the project directory and not a path under `.config/`.
