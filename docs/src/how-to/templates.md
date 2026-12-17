# Use custom licence templates

When `init` or `licence add` writes a licence text, you can override the bundled or SPDX text with your own Tera (`.tera`) template.

## Place a template in a project or global directory

Name text templates `<ID>.tera` and HTML templates `<ID>.html.tera` using the SPDX identifier's exact capitalisation (for example `MIT.tera` or `LicenseRef-Proprietary.tera`). Put the file in the first location that fits your scope:

1. Project templates: `${PRJ_CONFIG_HOME:-$PRJ_ROOT/.config}/licencify/templates/`
2. Global templates: the `templates` directory next to your global `config.toml`

If you keep shared templates in another directory, add that directory to `[template].paths` in your configuration:

```bash
licencify config set 'template.paths=["templates/licences"]'
```

## Use placeholders in templates

Inside a `.tera` file, use standard Tera variables for metadata:

- `{{ year }}` (defaults to the current year)
- `{{ author }}`
- `{{ company }}` (defaults to `author` when unset)
- `{{ email }}`
- `{{ date }}` (local date as `YYYY-MM-DD`)

SPDX angle-bracket placeholders (`<year>`, `<author>`, `<copyright holders>`) are also filled automatically. Unknown `{{ name }}` variables are left unchanged.

## Verify the rendered output

Preview your template before writing files:

```bash
licencify licence add MIT --author "Jane Doe" --year 2025 --dry-run
```

For the complete search order and fallback rules, see [Custom templates](../reference/templates.md).
