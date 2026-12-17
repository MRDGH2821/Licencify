# SPDX cache

Licencify keeps one SPDX cache for every project on the machine. The directory is `licencify/SPDX-Cache` under the platform cache directory. On Linux that is `${XDG_CACHE_HOME:-$HOME/.cache}/licencify/SPDX-Cache`. The cache has no time-based expiry. An unreadable index produces a warning, and Licencify then uses the embedded index.

`licencify cache` with no extra word prints the directory, the file count, and the size in bytes. `--json` prints `directory`, `files`, and `bytes` on standard output. The command does not download anything.

## cache update

`licencify cache update` downloads `licenses.json` and `exceptions.json` from the SPDX base URL and stores both files in the cache directory. The default base URL is `https://spdx.org/licenses`. `LICENCIFY_SPDX_URL` replaces that base when it is set. A transient network failure exits 75. The command prints the number of licences in the updated licence index.

## cache fetch

`licencify cache fetch` downloads detail JSON that is not already in the cache. With no identifier, it fetches every uncached licence detail and every uncached exception detail. With an identifier, it fetches that one file, or it prints that the identifier is already cached. An unknown identifier fails.

```bash
licencify cache
licencify cache update
licencify cache fetch
licencify cache fetch MIT
```

## cache clear

`licencify cache clear` shows the cache location and asks before it deletes cached SPDX details. `-n` or `--dry-run` prints the planned removal and deletes nothing. `-y` or `--yes` deletes without asking. The command removes files only inside `SPDX-Cache`. It does not delete project files, configuration, or custom templates.

`cache info` exits 2 and tells you to run `cache`. `cache fetch-all` exits 2 and tells you to run `cache fetch`.
