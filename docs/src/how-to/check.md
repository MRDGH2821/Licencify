# Check REUSE compliance

`licencify check` is a read-only REUSE 3.3 compliance check. It reports the REUSE version it checked. It does not create or edit files, including when the project has findings.

Omit the paths to cover the whole project. Pass paths when you want a smaller scope. The output names that scope, and it does not claim a result for every file. `--json` prints the result as JSON on standard output.

```bash
licencify check
licencify check src/lib.rs
licencify check --json
```

## What the check includes

The check honours ignore rules from Git, Mercurial, Fossil, Jujutsu, and Pijul. Root-relative `ignore-patterns` also exclude matches, and a negated pattern cannot bring a version-control ignore back into the check. If a required ignore rule cannot be read, the command fails instead of reporting a clean project.

Existing `SPDX-SnippetBegin` and `SPDX-SnippetEnd` blocks are read and validated. `annotate` does not create or edit those blocks. An explicit path that an ignore rule excludes is skipped, and the output says why.

## When the check fails

Findings exit 1. A usage error exits 2. A project whose `licencify.toml` still holds REUSE declarations that are not in `REUSE.toml` is not reported as compliant, so run `licencify sync` and then run `licencify check` again.
