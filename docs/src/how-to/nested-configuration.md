# Nest project configuration

Licencify reads versioned configuration at the project root and in nested directories.
Each directory can hold one shared file and one local override. Paths inside a file are
relative to the directory that file covers, and a file stored under `.config/` covers
the project directory that contains `.config`.

The shared file names are `licencify.toml`, `.licencify.toml`, `.config/licencify.toml`,
`.config/.licencify.toml`, and `.config/licencify/config.toml`. The local override uses
the same directory and inserts `.local` before `.toml`, so `licencify.toml` pairs with
`licencify.local.toml` and `config.toml` pairs with `config.local.toml`. Two shared
candidates in one directory are an error. A local file may exist when the shared file
does not.

## Find the project root

Licencify picks the root from the first rule that applies. An absolute `PRJ_ROOT` must
contain the current directory, and a current directory outside that root is an error.
Otherwise the root is the nearest supported version-control root, then the highest
ancestor that contains a shared Licencify file, then the current directory.

`PRJ_CONFIG_HOME` selects only the root configuration. When that variable and a standard
root file both exist, Licencify loads `PRJ_CONFIG_HOME` and warns that the standard file
was ignored. A new root file is written to `.config/licencify/config.toml`, or to
`$PRJ_CONFIG_HOME/licencify/config.toml` when the variable is set.

## Read layers from low to high

Effective values come from the global user file, then shared project files, then local
project files, then flags you pass on the command line. The global file is
`$XDG_CONFIG_HOME/licencify/config.toml`, or the platform configuration directory on
other systems. That file may contain `[default]` and `[template]` only.

A `.local.toml` file may contain `[default]`, `[template]`, `ignore-patterns`, and
`[annotations.licencify]`. It must not contain REUSE `SPDX-*` keys, so a machine-local
override cannot be copied into `REUSE.toml`. Both files require `version = 1` and
`licencify-version = 1`.

Matching `[[annotations]]` patterns across nested directories use `closest`,
`aggregate`, or `override`. `closest` is the default and keeps the nearest defining
file. `aggregate` combines list values, and the deeper single-value setting wins.
`override` lets the higher file win inside the same layer. Inside one `aggregate` file,
matching entries accumulate copyright and licence lists. `closest` and `override` keep
the last matching entry in that file.

## Set a value from the command line

`licencify config set <KEY>=<VALUE>` writes one TOML assignment. A bare key such as
`licence`, `author`, `year`, `format`, `basename`, `update-readme`, or `update-manifest`
is stored under `[default]`. `ignore-patterns` is a top-level array of strings.
`template.paths` replaces `[template].paths`.

`--annotation <PATH-PATTERN>` writes `[annotations.licencify]` for that pattern and
creates the `[[annotations]]` entry when it is missing. `--local` writes the local
override. `--global` writes the user file, and those two flags conflict. A local value
that hides a shared write produces a warning, and the local file is left unchanged.

```bash
licencify config get licence
licencify config list
licencify config set 'licence="MIT"'
licencify config set 'author="Jane Doe"'
licencify config set 'year="2025"'
licencify config set update-manifest=false
licencify config set 'ignore-patterns=["vendor/**"]'
licencify config set 'template.paths=["tpl"]'
licencify config set 'company="Ada Labs"' --annotation 'src/**'
```

String values keep TOML quotes. `year` is a four-digit string. `update-manifest` and
`update-readme` are booleans. `licence` accepts an SPDX expression, the alias
`proprietary` (stored as `LicenseRef-Proprietary`), or a `LicenseRef-` identifier.
`UNLICENSED` is rejected. Underscore keys such as `update_readme` and
`licence_file_name` are rejected. An unknown key warns and is ignored. `config get` and
`config list` take `--path` when you want annotation values for one project-relative
file.
