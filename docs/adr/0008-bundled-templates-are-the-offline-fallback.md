# Bundled templates are the offline fallback

_Amended by [ADR 0022](0022-reuse-cli-and-config-redesign.md) and [ADR 0026](0026-templates-exceptions-manifests-and-readme.md): project templates, global templates, `[template].paths`, and cached SPDX details precede fetched SPDX detail and bundled fallbacks._

Common licences ship as bundled templates so generation works with no network. A fetched SPDX detail is preferred when it exists. A bundled template is used when the fetch is missing or fails.
