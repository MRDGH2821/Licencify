use crate::cli::ConfigAction;
use anyhow::{Context, Result};

pub fn cmd_config(action: ConfigAction) -> Result<()> {
    match action {
        ConfigAction::Init { .. } => Err(crate::runtime::usage(
            "`config init` was removed. Use `init`.",
        )),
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
    let updated = crate::nested_config::set_value(key, value, annotation, local, global)?;
    if crate::config::invocation().json {
        println!(
            "{}",
            serde_json::json!({
                "key": key,
                "updated": updated,
            })
        );
    } else if updated {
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
    fn cmd_config_init_is_removed() {
        let error = cmd_config(ConfigAction::Init { _args: Vec::new() }).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("init"), "{message}");
        assert_eq!(crate::runtime::exit_code(&error), 2);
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
