use crate::{
    cli::CacheAction,
    fs::{Fs, global_fs},
    provider, spdx,
};
use anyhow::Context;
use std::{
    io::{IsTerminal, Write},
    path::Path,
};

fn cache_size(fs: &dyn Fs, dir: &Path) -> u64 {
    // SPDX details are stored as flat JSON files directly in this directory.
    fs.read_dir(dir)
        .iter()
        .filter_map(|path| fs.read_to_string(path))
        .map(|contents| contents.len() as u64)
        .sum()
}

pub fn cmd_cache(action: Option<CacheAction>) -> anyhow::Result<()> {
    match action {
        None => cmd_cache_info(),
        Some(CacheAction::Clear { yes, dry_run }) => cmd_cache_clear(yes, dry_run),
        Some(CacheAction::Update) => cmd_cache_update(),
        Some(CacheAction::Fetch { id }) => cmd_cache_fetch(id.as_deref()),
        Some(CacheAction::Info { .. }) => Err(crate::runtime::usage(
            "`cache info` was removed. Use `cache` to print the cache directory, file count, and size.",
        )),
        Some(CacheAction::FetchAll { .. }) => Err(crate::runtime::usage(
            "`cache fetch-all` was removed. Use `cache fetch`.",
        )),
    }
}

fn cmd_cache_info() -> anyhow::Result<()> {
    let dir = provider::spdx_cache_dir()?;
    let fs = global_fs();

    let count = if fs.exists(&dir) {
        fs.read_dir(&dir).len()
    } else {
        0
    };
    let bytes = cache_size(fs.as_ref(), &dir);
    if crate::config::invocation().json {
        println!(
            "{}",
            serde_json::json!({
                "directory": dir.display().to_string(),
                "files": count,
                "bytes": bytes,
            })
        );
        return Ok(());
    }
    println!("Cache directory: {}", dir.display());
    println!("Cached files: {}", count);
    println!("Cache size: {bytes} bytes");
    Ok(())
}

fn cmd_cache_clear(yes: bool, dry_run: bool) -> anyhow::Result<()> {
    let dir = provider::spdx_cache_dir()?;
    let fs = global_fs();
    if dry_run {
        let count = if fs.exists(&dir) {
            fs.read_dir(&dir).len()
        } else {
            0
        };
        if crate::config::invocation().json {
            println!(
                "{}",
                serde_json::json!({"directory": dir.display().to_string(), "files": count, "dry_run": true})
            );
        } else {
            println!(
                "Would clear {count} cached SPDX responses from {}",
                dir.display()
            );
        }
        return Ok(());
    }
    if !yes && (crate::config::invocation().no_input || !std::io::stdin().is_terminal()) {
        return Err(crate::runtime::usage(
            "Cache clear requires confirmation; pass --yes or use --dry-run".to_string(),
        ));
    }
    if !yes {
        print!("Clear {}? [y/N] ", dir.display());
        std::io::stdout().flush().ok();
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer).ok();
        if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            println!("Aborted.");
            return Ok(());
        }
    }

    let count = if fs.exists(&dir) {
        let n = fs.read_dir(&dir).len();
        fs.remove_dir_all(&dir)?;
        n
    } else {
        0
    };
    if crate::config::invocation().json {
        println!(
            "{}",
            serde_json::json!({"directory": dir.display().to_string(), "files_cleared": count})
        );
    } else {
        println!(
            "Cleared {} cached SPDX responses from {}",
            count,
            dir.display()
        );
    }
    Ok(())
}

fn cmd_cache_update() -> anyhow::Result<()> {
    let dir = provider::spdx_cache_dir()?;
    let fs = global_fs();
    if !fs.exists(&dir) {
        fs.create_dir_all(&dir)
            .context("Failed to create SPDX cache directory")?;
    }

    let mut licence_count = 0;
    for (filename, kind) in [
        ("licenses.json", "licence"),
        ("exceptions.json", "exception"),
    ] {
        let url = format!("{}/{}", provider::spdx_base_url(), filename);
        let mut resp = ureq::get(&url)
            .call()
            .context(format!("Failed to fetch SPDX {kind} index"))?;
        let body = resp
            .body_mut()
            .read_to_string()
            .context(format!("Failed to read SPDX {filename} response"))?;

        if kind == "licence" {
            let index: spdx::SpdxIndex = serde_json::from_str(&body)
                .context("Failed to parse SPDX licenses.json response")?;
            licence_count = index.licenses.len();
        } else {
            let _: spdx::SpdxExceptionIndex = serde_json::from_str(&body)
                .context("Failed to parse SPDX exceptions.json response")?;
        }
        fs.write(&dir.join(filename), &body)
            .context(format!("Failed to write SPDX {filename} cache"))?;
    }

    if crate::config::invocation().json {
        println!("{}", serde_json::json!({ "licences": licence_count }));
    } else {
        println!("Updated SPDX licence index ({} licences)", licence_count);
    }
    Ok(())
}

fn emit_fetch_one(id: &str, cached: bool) {
    if crate::config::invocation().json {
        println!(
            "{}",
            serde_json::json!({
                "id": id,
                "cached": cached,
                "fetched": !cached,
            })
        );
    } else if cached {
        println!("{id} is already cached");
    } else {
        println!("Fetched {id}");
    }
}

fn cmd_cache_fetch(id: Option<&str>) -> anyhow::Result<()> {
    let dir = provider::spdx_cache_dir()?;
    let fs = global_fs();
    let prov = provider::LicenseProvider::with_spdx_cache(&dir)?;

    match id {
        Some(license_id) => {
            if prov.get_cached(license_id).is_some() {
                emit_fetch_one(license_id, true);
                return Ok(());
            }
            let exception_index = spdx::SpdxExceptionIndex::load_with_cache(&dir)?;
            if exception_index.find(license_id).is_some() {
                let path = dir.join(format!("{license_id}.json"));
                let url = format!(
                    "{}/exceptions/{}.json",
                    provider::spdx_base_url(),
                    license_id
                );
                let mut resp = ureq::get(&url).call().context(format!(
                    "Failed to fetch SPDX exception detail for '{license_id}'"
                ))?;
                let body = resp
                    .body_mut()
                    .read_to_string()
                    .context("Failed to read SPDX exception detail response")?;
                let _: serde_json::Value = serde_json::from_str(&body)
                    .context("Failed to parse SPDX exception detail response")?;
                if let Err(error) = fs.write(&path, &body) {
                    eprintln!(
                        "Warning: fetched {}, but could not cache SPDX exception detail: {error:#}",
                        license_id
                    );
                }
                emit_fetch_one(license_id, false);
                return Ok(());
            }
            prov.fetch_detail(license_id)?;
            emit_fetch_one(license_id, false);
            Ok(())
        }
        None => {
            let index = spdx::SpdxIndex::load_with_cache(&dir)?;
            let exception_index = spdx::SpdxExceptionIndex::load_with_cache(&dir)?;
            let total = index.licenses.len() + exception_index.exceptions.len();
            let mut fetched = 0usize;
            let mut skipped = 0usize;
            let mut failed = 0usize;

            for (i, license) in index.licenses.iter().enumerate() {
                let id = &license.license_id;

                if prov.get_cached(id).is_some() {
                    skipped += 1;
                    continue;
                }

                eprint!("\r[{}/{}] Fetching {}...", i + 1, total, id);
                std::io::stderr().flush().ok();

                match prov.fetch_detail(id) {
                    Ok(_) => {
                        fetched += 1;
                    }
                    Err(e) => {
                        eprintln!("\n  ⚠ Failed to cache {}: {}", id, e);
                        failed += 1;
                    }
                }
            }

            for (i, exception) in exception_index.exceptions.iter().enumerate() {
                let id = &exception.exception_id;
                let path = dir.join(format!("{id}.json"));
                if fs.exists(&path) {
                    skipped += 1;
                    continue;
                }
                let offset = index.licenses.len() + i + 1;
                eprint!("\r[{}/{}] Fetching {}...", offset, total, id);
                std::io::stderr().flush().ok();
                let url = format!("{}/exceptions/{}.json", provider::spdx_base_url(), id);
                match ureq::get(&url).call() {
                    Ok(mut resp) => match resp.body_mut().read_to_string() {
                        Ok(body) if serde_json::from_str::<serde_json::Value>(&body).is_ok() => {
                            if let Err(error) = fs.write(&path, &body) {
                                eprintln!("\n  ⚠ Failed to cache {}: {}", id, error);
                                failed += 1;
                            } else {
                                fetched += 1;
                            }
                        }
                        Ok(_) => {
                            eprintln!("\n  ⚠ Failed to cache {}: invalid JSON", id);
                            failed += 1;
                        }
                        Err(error) => {
                            eprintln!("\n  ⚠ Failed to cache {}: {}", id, error);
                            failed += 1;
                        }
                    },
                    Err(error) => {
                        eprintln!("\n  ⚠ Failed to cache {}: {}", id, error);
                        failed += 1;
                    }
                }
            }

            if fetched > 0 || failed > 0 {
                eprint!("\r{:width$}\r", "", width = 60);
                std::io::stderr().flush().ok();
            }

            if crate::config::invocation().json {
                println!(
                    "{}",
                    serde_json::json!({
                        "fetched": fetched,
                        "skipped": skipped,
                        "failed": failed,
                        "total": total,
                    })
                );
            } else {
                println!(
                    "Done. {} fetched, {} skipped (already cached), {} failed out of {} total",
                    fetched, skipped, failed, total
                );
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::CacheAction;
    use crate::fs::{FsGuard, MemFs};
    use std::sync::Arc;

    #[test]
    fn cmd_cache_info_with_empty_cache() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new()) as Arc<dyn crate::fs::Fs>;
        crate::fs::set_global_fs(fs.clone());
        let removed = cmd_cache(Some(CacheAction::Info { _args: Vec::new() })).unwrap_err();
        assert_eq!(crate::runtime::exit_code(&removed), 2);

        let bare = cmd_cache(None);
        assert!(bare.is_ok());
    }

    #[test]
    fn cmd_cache_clear_removes_only_spdx_cache() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new());
        let dir = provider::spdx_cache_dir().unwrap();
        let parent = dir.parent().unwrap();
        fs.create_dir_all(&dir).unwrap();
        fs.write_file(dir.join("MIT.json"), "{}");
        fs.write_file(parent.join("settings.json"), "{}");
        assert_eq!(cache_size(fs.as_ref(), &dir), 2);
        crate::fs::set_global_fs(fs.clone());

        cmd_cache(Some(CacheAction::Clear {
            yes: true,
            dry_run: false,
        }))
        .unwrap();

        assert!(!fs.exists(&dir.join("MIT.json")));
        assert!(fs.exists(&parent.join("settings.json")));
    }

    #[test]
    fn cmd_cache_fetch_skips_already_cached() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new());
        let dir = provider::spdx_cache_dir().unwrap();
        fs.create_dir_all(&dir).unwrap();
        fs.write_file(
            dir.join("MIT.json"),
            r#"{"licenseId":"MIT","name":"MIT License","licenseText":"cached"}"#,
        );
        crate::fs::set_global_fs(fs.clone());

        let result = cmd_cache(Some(CacheAction::Fetch {
            id: Some("MIT".to_string()),
        }));
        assert!(result.is_ok());
        assert_eq!(
            fs.read_to_string(&dir.join("MIT.json")).unwrap(),
            r#"{"licenseId":"MIT","name":"MIT License","licenseText":"cached"}"#
        );
    }

    #[test]
    fn cmd_cache_fetch_fails_on_unknown_id() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new());
        crate::fs::set_global_fs(fs);

        let result = cmd_cache(Some(CacheAction::Fetch {
            id: Some("UNKNOWN-NEVER-EXISTS".to_string()),
        }));
        assert!(result.is_err());
    }
}
