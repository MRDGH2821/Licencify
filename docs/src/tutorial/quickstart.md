# Quick start

This tutorial adds an MIT licence to a project and runs a REUSE 3.3 compliance check. You need `licencify` on your `PATH`. If the command is missing, follow [Install](install.md) and return to this page.

`init` creates the shared project file when no shared configuration exists, and it does not overwrite a file that is already there. The usual path is `.config/licencify/config.toml`. When `PRJ_CONFIG_HOME` is set, the root file is `$PRJ_CONFIG_HOME/licencify/config.toml` instead.

## Set the licence

Run `init` once so the shared file exists. Then set the licence, the copyright holder, and the year. Each assignment is a TOML value, so a string keeps its quotes.

```bash
licencify init
licencify config set 'licence="MIT"'
licencify config set 'author="Jane Doe"'
licencify config set 'year="2025"'
```

## Write the licence files

Run `init` again and accept the preview with `--yes`. For this single licence, Licencify writes `LICENSES/MIT.txt` and a root notice such as `LICENCE`. It leaves the README and the package manifests unchanged, because this command line does not pass `--update-readme` or `--update-manifest`.

```bash
licencify init --yes
```

## Record copyright on source files

`init` writes the licence texts. It does not add a copyright header to every source file. Use `annotate` for the headers, and pass `--yes` when you already accept the preview.

```bash
licencify annotate --licence MIT --author "Jane Doe" --year 2025 --yes
```

## Run the compliance check

`licencify check` reads the project and does not write files. A project with no findings exits 0. Findings exit 1, and the command prints those findings on standard output.

```bash
licencify check
```

When the result says that REUSE information still lives only in `licencify.toml`, run `licencify sync --yes` and then run `licencify check` again. `sync` copies those declarations into `REUSE.toml`. The [annotate guide](../how-to/annotate.md) and the [synchronise guide](../how-to/sync.md) describe those commands in more detail.
