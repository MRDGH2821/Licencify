# Cache uses update, fetch, and a bare command

_Amended by [ADR 0022](0022-reuse-cli-and-config-redesign.md): `cache update` refreshes both `licenses.json` and `exceptions.json`, `cache fetch` covers both licence and exception details, `cache clear` requires confirmation (or `-y`/`--yes`), and `licencify apply` is superseded by `init`, `annotate`, and `sync`._

`cache update` refreshes `licenses.json` only. `cache fetch` with no id downloads every uncached detail JSON. `cache fetch <id>` downloads that one id and does not refetch a copy already in the cache. Neither form refreshes `licenses.json`.

`licencify cache` with no subcommand prints the cache directory, the file count, and the size. Changing the project's licence is `licencify apply` ([ADR 0016](0016-project-licences-are-applied.md)).

## Considered options

- Keep the long names `update-spdx-index` and `cache fetch-all`.
- Use flags `--update` and `--fetch` on `cache`. Verb flags were rejected. Git retired `git config --get` in favour of `git config get`.
- Keep a `cache info` subcommand for the directory, count, and size.
- `cache fetch` always downloads every uncached detail and takes no id.
