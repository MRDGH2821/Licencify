use crate::{detect, fs::global_fs, licence_name::LicenceName};
use std::path::Path;

pub fn cmd_detect(file: Option<&Path>, exceptions: bool) -> anyhow::Result<()> {
    let fs = global_fs();

    if let Some(path) = file {
        let content = fs
            .read_to_string(path)
            .ok_or_else(|| anyhow::anyhow!("Could not read file '{}'", path.display()))?;
        if let Some(spdx_id) = detect::detect_license(&content) {
            let candidates = if exceptions {
                vec![spdx_id.to_string()]
            } else {
                vec![spdx_id.to_string()]
            };
            if crate::config::invocation().json {
                println!(
                    "{}",
                    serde_json::json!({"file": path.display().to_string(), "matches": candidates})
                );
            } else {
                println!("Detected: {}", spdx_id);
            }
            return Ok(());
        }
        if crate::config::invocation().json {
            println!(
                "{}",
                serde_json::json!({"file": path.display().to_string(), "matches": []})
            );
        } else {
            println!("No licence match found in {}", path.display());
        }
        return Ok(());
    }

    for name in LicenceName::candidates() {
        let path = std::path::Path::new(name);
        if fs.exists(path)
            && let Some(content) = fs.read_to_string(path)
        {
            if let Some(spdx_id) = detect::detect_license(&content) {
                println!("Detected: {} ({})", spdx_id, name);
                return Ok(());
            } else {
                println!("Found {} but could not determine license type", name);
                println!("Hint: use 'licencify search' to find the right SPDX ID");
                return Ok(());
            }
        }
    }

    eprintln!("No license file found in current directory");
    eprintln!("Hint: use 'licencify add <SPDX-ID>' to add one");
    anyhow::bail!("No license file found in current directory");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::{FsGuard, MemFs};
    use std::sync::Arc;

    #[test]
    fn cmd_detect_finds_mit_license() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new()) as Arc<dyn crate::fs::Fs>;
        crate::fs::set_global_fs(fs.clone());
        fs.write(
            std::path::Path::new("LICENSE"),
            "MIT License\n\nPermission is hereby granted, free of charge...",
        )
        .unwrap();
        let result = cmd_detect(None, false);
        assert!(result.is_ok());
    }

    #[test]
    fn cmd_detect_returns_err_when_no_license() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new()) as Arc<dyn crate::fs::Fs>;
        crate::fs::set_global_fs(fs.clone());
        let result = cmd_detect(None, false);
        assert!(result.is_err());
    }

    #[test]
    fn cmd_detect_finds_unlicensed() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new()) as Arc<dyn crate::fs::Fs>;
        crate::fs::set_global_fs(fs.clone());
        fs.write(
            std::path::Path::new("LICENSE"),
            "All Rights Reserved\nProprietary and confidential",
        )
        .unwrap();
        let result = cmd_detect(None, false);
        assert!(result.is_ok());
    }
}
