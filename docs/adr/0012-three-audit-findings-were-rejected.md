# Three audit findings were rejected

_Amended by [ADR 0022](0022-reuse-cli-and-config-redesign.md): component-prefix `[[subdirs]]` matching is superseded by REUSE-style path pattern rules (`*`, `**`) in `[[annotations]]`. The `Runner` trait seam and fetching unbundled SPDX ids remain._

Subdir matching requires a path separator after the prefix, so `src/foobar` does not match `src/foo`. The `Runner` trait stays the git-author seam. Extra SPDX ids such as BSL-1.0 are fetched, not bundled.
