use anyhow::Result;
use std::path::PathBuf;

pub fn cmd_report(
    output: Option<PathBuf>,
    creator_person: Option<String>,
    creator_organization: Option<String>,
) -> Result<()> {
    crate::reuse_check::report(
        output.as_deref(),
        creator_person.as_deref(),
        creator_organization.as_deref(),
    )
}
