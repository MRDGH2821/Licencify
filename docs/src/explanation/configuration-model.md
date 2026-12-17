# Layered configuration

Licencify separates machine-local preferences from shared team configuration and REUSE coverage rules.

## Precedence from lowest to highest

When resolving a setting, Licencify merges layers in this order:

1. **Global user config** (`$XDG_CONFIG_HOME/licencify/config.toml` on Linux, or the platform config directory): May contain `[default]` and `[template]` only. Use this for personal defaults such as your author name or email.
2. **Shared project config** (such as `.config/licencify/config.toml` or `licencify.toml`): Checked into version control so every contributor shares the same project defaults and `[[annotations]]`.
3. **Local project override** (such as `config.local.toml` or `licencify.local.toml`): Git-ignored personal overrides for `[default]`, `[template]`, `ignore-patterns`, and `[annotations.licencify]`. Local files cannot hold `SPDX-*` keys so machine-local settings never leak into `REUSE.toml`.
4. **Command-line flags:** Explicit flags always win for that invocation.

## Nested directories and REUSE.toml

Large repositories and monorepos can place `licencify.toml` files in subdirectories. Paths inside each file are relative to the directory it covers. When multiple `[[annotations]]` entries match a file, `precedence` (`closest`, `aggregate`, or `override`) controls whether the nearest rule wins or list values accumulate.

Because external REUSE tools read `REUSE.toml` rather than `licencify.toml`, `licencify sync` copies REUSE `[[annotations]]` from `licencify.toml` into `REUSE.toml` in the same covered directory. `[default]` is never copied as a blanket `path = "**"` rule.
