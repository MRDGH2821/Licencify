use std::path::PathBuf;

use super::init::project_licences;
use crate::config::invocation;
use crate::readme::{self, ReadmeStatus};

pub fn cmd_readme_check(path: Option<PathBuf>) -> anyhow::Result<()> {
    let licences = project_licences()?;
    let status = readme::sync_readme(
        path.as_deref(),
        &licences.ids,
        licences.single,
        false,
        false,
    )?;
    emit(&status, "readme check")?;
    if status.drift {
        return Err(crate::runtime::compliance());
    }
    Ok(())
}

pub fn cmd_readme_update(path: Option<PathBuf>, dry_run: bool, yes: bool) -> anyhow::Result<()> {
    let licences = project_licences()?;
    let preview = readme::sync_readme(
        path.as_deref(),
        &licences.ids,
        licences.single,
        dry_run,
        false,
    )?;
    if !dry_run && preview.drift {
        let proceed = super::generate::confirm_proceed(
            yes,
            "Update the README licence section? [y/N] ",
            false,
        )?;
        if !proceed {
            println!("Left the README unchanged.");
            return Ok(());
        }
    }
    let status = if dry_run || !preview.drift {
        preview
    } else {
        readme::sync_readme(path.as_deref(), &licences.ids, licences.single, false, true)?
    };
    emit(&status, "readme update")?;
    Ok(())
}

fn emit(status: &ReadmeStatus, command: &str) -> anyhow::Result<()> {
    if invocation().json {
        println!(
            "{}",
            serde_json::json!({
                "command": command,
                "path": status.path,
                "drift": status.drift,
                "changed": status.changed,
                "dry_run": status.dry_run,
            })
        );
    } else if status.path.is_none() {
        println!("No Markdown README found.");
    } else if status.dry_run && status.changed {
        println!(
            "Would update {}.",
            status.path.as_deref().unwrap_or("README")
        );
    } else if status.changed {
        println!("Updated {}.", status.path.as_deref().unwrap_or("README"));
    } else if status.drift {
        println!(
            "{} licence section is out of date.",
            status.path.as_deref().unwrap_or("README")
        );
    } else {
        println!(
            "{} is up to date.",
            status.path.as_deref().unwrap_or("README")
        );
    }
    for warning in &status.warnings {
        crate::config::warn(warning);
    }
    Ok(())
}
