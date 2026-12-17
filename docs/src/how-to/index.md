# How-to guides

Each page on this path solves one task with the REUSE 3.3 commands. Read the page that matches the task, and run the commands in the order they appear. These guides assume that `licencify` is already on your `PATH`. Flag lists live in the [command reference](../reference/cli.md).

- [Start a project](init.md) creates the shared configuration and the licence texts.
- [Discover, add, and detect licences](licence.md) browses SPDX licences, writes `LICENSES/` files, and inspects existing notices.
- [Annotate files](annotate.md) adds copyright and licence metadata to covered files.
- [Check compliance](check.md) reads the project and reports REUSE findings.
- [Write an SPDX report](report.md) prints an SPDX 2.3 tag-value document.
- [Synchronise REUSE.toml](sync.md) copies declarations out of `licencify.toml`.
- [Keep your README in sync](readme.md) checks and updates the managed README licence section.
- [Use custom templates](templates.md) overrides bundled or SPDX texts with `.tera` files.
- [Nest configuration](nested-configuration.md) explains layered `licencify.toml` files.
- [Migrate configuration](migrate.md) converts an old file to version 1.
