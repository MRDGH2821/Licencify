use crate::{
    cli::ConfigAction,
    config::{CONFIG_KEYS, Config},
    fs::global_fs,
};
use anyhow::{Context, Result};

pub fn cmd_config(action: ConfigAction) -> Result<()> {
    match action {
        ConfigAction::Init => cmd_config_init(),
        ConfigAction::Get { key } => cmd_config_get(&key),
        ConfigAction::List => cmd_config_list(),
        ConfigAction::Set { assignment } => cmd_config_set(&assignment),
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

fn cmd_config_get(key: &str) -> Result<()> {
    let config = Config::load_effective(None)?;
    let known = CONFIG_KEYS.contains(&key);
    let value = known.then(|| config_value(&config, key)).flatten();
    if crate::config::invocation().json {
        println!(
            "{}",
            serde_json::json!({
                "key": key,
                "value": value,
            })
        );
    } else if known {
        println!("{}", value.unwrap_or_else(|| "(not set)".into()));
    }
    if !known {
        crate::config::warn(format!("unknown config key `{key}`; ignored"));
    }
    Ok(())
}

fn cmd_config_list() -> Result<()> {
    let fs = global_fs();
    for (name, path) in [
        ("Global", Config::global_path()?),
        ("Project", Config::project_path()?),
        ("Local", Config::local_path()?),
    ] {
        println!(
            "{name} config: {} {}",
            if fs.exists(&path) { "✓" } else { "✗" },
            path.display()
        );
    }
    let config = Config::load_effective(None)?;
    println!("[default]");
    print!("{}", toml::to_string(&config.default)?);
    Ok(())
}

fn cmd_config_set(assignment: &str) -> Result<()> {
    let (key, value) = assignment
        .split_once('=')
        .context("Expected config assignment in the form <option>=<value>")?;
    if Config::set_value(key, value)? {
        println!("Updated configuration `{key}`");
    }
    Ok(())
}

fn config_value(config: &Config, key: &str) -> Option<String> {
    let default = &config.default;
    Some(match key {
        "author" => default.author.as_deref()?.to_owned(),
        "company" => default.company.as_deref()?.to_owned(),
        "email" => default.email.as_deref()?.to_owned(),
        "licence" => {
            let value = default.license.as_deref()?;
            if value.eq_ignore_ascii_case("proprietary")
                || value.eq_ignore_ascii_case("LicenseRef-Proprietary")
            {
                "LicenseRef-Proprietary".to_string()
            } else {
                value.to_string()
            }
        }
        "format" => default.format.as_deref()?.to_owned(),
        "year" => default.year.as_deref()?.to_owned(),
        "basename" => default.basename.as_deref()?.to_owned(),
        "update-readme" => default.update_readme?.to_string(),
        "update-manifest" => default.update_manifest?.to_string(),
        "additional-licences" => format!("{:?}", default.additional_licences.as_ref()?),
        _ => return None,
    })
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
        let result = cmd_config(ConfigAction::List);
        assert!(result.is_ok());
    }
}
