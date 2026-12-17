# Command tests cover the CLI

_Amended by [ADR 0022](0022-reuse-cli-and-config-redesign.md) and [ADR 0023](0023-reuse-cli-commands-and-conventions.md): legacy `add` and top-level `detect` are replaced by `init`, `annotate`, and `licence detect`; command-level binary integration tests remain required._

Command handlers are tested, not only the libraries they call. The commands are the user-facing seam, and a library test does not show that `add` or `detect` still works.
