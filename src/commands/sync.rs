pub fn cmd_sync(dry_run: bool, yes: bool) -> anyhow::Result<()> {
    crate::sync::sync(dry_run, yes)
}
