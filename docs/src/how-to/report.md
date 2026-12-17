# Write an SPDX report

`licencify report` writes an SPDX 2.3 tag-value report and does not modify the project. The report omits concluded licence fields. It reads the same coverage information as `check`, including existing `SPDX-SnippetBegin` and `SPDX-SnippetEnd` blocks.

By default the report goes to standard output. `-o` or `--output` writes that report to a file instead. `--creator-person` and `--creator-organization` add optional Creator lines when you want those names in the document.

```bash
licencify report
licencify report --output project.spdx
licencify report --creator-person "Ada Lovelace" --creator-organization "Example"
```

The command does not change headers, `REUSE.toml`, or files under `LICENSES/`. A runtime failure exits 1. A usage error, such as a bad flag, exits 2.
