# Custom templates

Licencify fills licence text from the first template it can read. The search order is fixed. A custom file that exists but cannot be read stops the command. Licencify does not skip that file and try the next source.

1. Project templates in `${PRJ_CONFIG_HOME:-$PRJ_ROOT/.config}/licencify/templates/`.
2. Global templates in the `templates` directory next to the global `config.toml`.
3. Directories listed in `[template].paths`, in the order you wrote them.
4. Cached SPDX detail in the user SPDX cache.
5. SPDX detail fetched for this run.
6. The bundled text shipped with the binary.

`LicenseRef-Proprietary` does not use the SPDX fetch. After the custom directories, it uses the bundled proprietary notice.

## File names

Text templates are named `<ID>.tera`. HTML templates are named `<ID>.html.tera`. Use the SPDX identifier's own capitalisation, for example `Apache-2.0.tera` or `LicenseRef-Proprietary.tera`. A legacy lowercase name, or `proprietary.tera`, still loads. Licencify warns and prints the filename to use.

The bundled set includes MIT, Apache-2.0, GPL-2.0-only, GPL-3.0-only, AGPL-3.0-only, LGPL-3.0-only, BSD-2-Clause, BSD-3-Clause, MPL-2.0, Unlicense, CC0-1.0, ISC, WTFPL, and LicenseRef-Proprietary. Other SPDX identifiers use cached or fetched detail when no custom file exists.

## Placeholders

Tera replaces `year`, `author`, `company`, `email`, and `date`. `company` defaults to the author when you do not set it. `year` defaults to the current year. `date` is the local date as `YYYY-MM-DD`. Unknown `{{ name }}` placeholders are left as you wrote them.

SPDX angle-bracket placeholders are also filled, in both raw and HTML-encoded form: `<year>`, `<author>`, and `<copyright holders>`. If you ask for HTML or Markdown and no HTML source exists, Licencify warns and writes plain text. `licence add` then uses the `.txt` extension for that fallback.
