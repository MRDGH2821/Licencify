# Offline mode and the SPDX cache

Licencify can render licence text and metadata without a network. It looks for a template or SPDX detail in a fixed order and stops at the first readable source.

## Template source order

1. Project templates in `${PRJ_CONFIG_HOME:-$PRJ_ROOT/.config}/licencify/templates/`.
2. Global templates in the `templates` directory next to your global `config.toml`.
3. Directories listed in `[template].paths`, in the order you wrote them.
4. Cached SPDX detail in the user SPDX cache.
5. SPDX detail fetched for the current run.
6. The bundled text shipped with the binary.

`LicenseRef-Proprietary` does not use the fetch. After the custom directories it uses the bundled proprietary notice. A custom template that exists but cannot be read stops the command rather than falling through to the next source.

## Where the cache lives

The cache is one user-level directory under `${XDG_CACHE_HOME:-$HOME/.cache}/licencify/SPDX-Cache/`, or the platform equivalent. It is shared across projects and has no automatic time-based expiry. `cache update` refreshes both `licenses.json` and `exceptions.json`, and `cache fetch` covers licence and exception details. See [Cache reference](../reference/cache.md) for the commands.

`cache clear` removes only this cache directory. It never changes project files, configuration, or custom templates.

## Proprietary and unlicensed text

`LicenseRef-Proprietary` marks a notice whose terms you define rather than one that comes from SPDX. The bundled proprietary notice supplies its text. `proprietary` in a file is the alias, and `Unlicense` stays a separate licence.

## When the network is unavailable

Common licences ship as bundled templates so generation works offline. The bundled set includes MIT, Apache-2.0, GPL-2.0-only, GPL-3.0-only, AGPL-3.0-only, LGPL-3.0-only, BSD-2-Clause, BSD-3-Clause, MPL-2.0, Unlicense, CC0-1.0, ISC, WTFPL, and LicenseRef-Proprietary. Other identifiers use cached or fetched detail when no custom file exists.

If a fetch succeeds but caching fails, Licencify warns and still uses the fetched text for that operation.
