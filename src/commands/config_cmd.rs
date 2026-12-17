use crate::{cli::ConfigAction, config::Config, fs::global_fs};
use anyhow::{Context, Result};

pub fn cmd_config(action: ConfigAction) -> Result<()> {
    match action {
        ConfigAction::Init => cmd_config_init(),
        ConfigAction::Get { key, path } => cmd_config_get(&key, path.as_deref()),
        ConfigAction::List { path } => cmd_config_list(path.as_deref()),
        ConfigAction::Set {
            assignment,
            annotation,
            local,
            global,
        } => cmd_config_set(&assignment, annotation.as_deref(), local, global),
        ConfigAction::Migrate { dry_run, yes } => {
            crate::nested_config::migrate(dry_run, yes, crate::config::invocation().json)
        }
    }
}

fn cmd_config_init() -> Result<()> {
    let fs = global_fs();
    let path = Config::project_path()?;
    if fs.exists(&path) {
        println!("Project config already exists: {}", path.display());
        return Ok(());
    }
    Config::default().save_to_path(&path)?;
    println!("Created project config: {}", path.display());
    Ok(())
}

fn cmd_config_get(key: &str, path: Option<&str>) -> Result<()> {
    crate::nested_config::get(key, path)
}

fn cmd_config_list(path: Option<&str>) -> Result<()> {
    crate::nested_config::list(path)
}

fn cmd_config_set(
    assignment: &str,
    annotation: Option<&str>,
    local: bool,
    global: bool,
) -> Result<()> {
    let (key, value) = assignment
        .split_once('=')
        .context("Expected config assignment in the form <option>=<value>")?;
    if crate::nested_config::set_value(key, value, annotation, local, global)? {
        println!("Updated configuration `{key}`");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::ConfigAction;
    use crate::fs::{FsGuard, MemFs};
    use std::sync::Arc;

    #[test]
    fn cmd_config_init_creates_project_config() {
        let _guard = FsGuard::new();
        // Need Cargo.toml so config init can detect the project root
        let fs = Arc::new(MemFs::new()) as Arc<dyn crate::fs::Fs>;
        crate::fs::set_global_fs(fs.clone());
        fs.write(
            std::path::Path::new("Cargo.toml"),
            "[package]\nname = \"test\"\n",
        )
        .unwrap();
        let result = cmd_config(ConfigAction::Init);
        assert!(result.is_ok());
    }

    #[test]
    fn cmd_config_list_succeeds_without_config() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new()) as Arc<dyn crate::fs::Fs>;
        crate::fs::set_global_fs(fs.clone());
        let result = cmd_config(ConfigAction::List { path: None });
        assert!(result.is_ok());
    }
}
