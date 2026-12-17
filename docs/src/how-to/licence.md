# Discover, add, and detect licences

Use `licencify licence` (or `licencify license`) to browse SPDX identifiers, write licence text files into `LICENSES/`, or inspect an existing notice file.

## List or search SPDX licences

List available licences or filter by OSI-approved and FSF-libre status. Pass `--exceptions` to list SPDX licence exceptions instead, and `--limit` to cap the number of rows.

```bash
licencify licence list --osi-only --limit 20
licencify licence search "Apache"
licencify licence list --exceptions --limit 20
```

To confirm an exact identifier and its full name, use `licence show`:

```bash
licencify licence show MIT
licencify licence show Classpath-exception-2.0 --exceptions
```

## Add licence text files

`licence add` writes `LICENSES/<ID>.<ext>` from the selected template or SPDX detail. Pass `-n` (`--dry-run`) to preview the planned paths without writing, or `-y` (`--yes`) to write without a confirmation prompt.

```bash
licencify licence add MIT --author "Jane Doe" --year 2025 --dry-run
licencify licence add MIT Apache-2.0 --author "Jane Doe" --year 2025 --yes
```

Use `--format` (`txt`, `html`, or `md`), `--company`, and `--email` when your template uses those placeholders.

## Detect a licence in an existing file

Run `licence detect` against a notice file to see candidate SPDX matches. Pass `--exceptions` to include SPDX exception texts in the comparison.

```bash
licencify licence detect LICENSE
licencify licence detect LICENSE --exceptions
```

Detection results are evidence rather than a legal guarantee, so confirm the reported identifier before adding it to your configuration.
