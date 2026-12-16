# Project config uses the PRJ directory

_Amended by [ADR 0022](0022-reuse-cli-and-config-redesign.md): `.config/licencify/config.toml` (or `$PRJ_CONFIG_HOME/licencify/config.toml`) remains the default root location, alongside nested project config filenames (`licencify.toml`, `.licencify.toml`, `.config/licencify.toml`, `.config/.licencify.toml`, `.config/licencify/config.toml`, and `.local.toml` overrides) and REUSE `[[annotations]]` path patterns replacing `[[subdirs]]`.
`config set` writes to the nearest existing shared file by default (or `--local`/`--global`)._

An early plan stored project settings in a root `licencify.toml` and wrote `config set` only to the user file. That split version-controlled settings from the command that edits them. Project settings live in the PRJ config directory. `config set` writes the shared project file, or an exact-path subdir entry when run from a subdirectory. The product spec has the full precedence.
