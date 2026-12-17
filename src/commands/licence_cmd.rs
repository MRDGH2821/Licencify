use crate::{
    cli::{LicenceAction, LicenseFormat},
    provider::LicenseProvider,
    resolution, spdx, template,
};
use anyhow::Context;
use std::path::Path;

pub fn cmd_licence(action: LicenceAction) -> anyhow::Result<()> {
    match action {
        LicenceAction::List {
            osi_only,
            fsf_only,
            limit,
            exceptions,
        } => {
            if exceptions {
                return cmd_exception_list(limit);
            }
            crate::commands::cmd_list(osi_only, fsf_only, limit)
        }
        LicenceAction::Search {
            query,
            osi_only,
            fsf_only,
            limit,
            exceptions,
        } => {
            if exceptions {
                return cmd_exception_search(&query, limit);
            }
            cmd_license_search(&query, osi_only, fsf_only, limit)
        }
        LicenceAction::Show { id, exceptions } => cmd_show(&id, exceptions),
        LicenceAction::Add {
            ids,
            year,
            author,
            company,
            email,
            format,
            dry_run,
            yes,
        } => cmd_add(&ids, year, author, company, email, format, dry_run, yes),
        LicenceAction::Detect { file, exceptions } => {
            crate::commands::cmd_detect(file.as_deref(), exceptions)
        }
    }
}

fn cmd_license_search(
    query: &str,
    osi_only: bool,
    fsf_only: bool,
    limit: Option<usize>,
) -> anyhow::Result<()> {
    let provider = LicenseProvider::load()?;
    let mut licenses: Vec<_> = provider
        .search(query)
        .into_iter()
        .filter(|license| {
            (!osi_only || license.is_osi_approved) && (!fsf_only || license.is_fsf_libre)
        })
        .collect();
    licenses.sort_by(|a, b| a.license_id.cmp(&b.license_id));
    if let Some(limit) = limit {
        licenses.truncate(limit);
    }
    if crate::config::invocation().json {
        println!(
            "{}",
            serde_json::to_string(
                &licenses
                    .iter()
                    .map(|license| serde_json::json!({
                        "id": license.license_id,
                        "name": license.name,
                        "osi": license.is_osi_approved,
                        "fsf": license.is_fsf_libre,
                        "deprecated": license.is_deprecated_license_id,
                    }))
                    .collect::<Vec<_>>()
            )?
        );
    } else {
        for license in &licenses {
            println!("{} {}", license.license_id, license.name);
        }
        println!("\n{} licenses found", licenses.len());
    }
    Ok(())
}

fn cmd_exception_list(limit: Option<usize>) -> anyhow::Result<()> {
    let dir = crate::provider::spdx_cache_dir()?;
    let index = spdx::SpdxExceptionIndex::load_with_cache(&dir)?;
    let mut exceptions: Vec<_> = index.exceptions.iter().collect();
    exceptions.sort_by(|a, b| a.exception_id.cmp(&b.exception_id));
    if let Some(limit) = limit {
        exceptions.truncate(limit);
    }
    if crate::config::invocation().json {
        let rows: Vec<_> = exceptions
            .iter()
            .map(|exception| {
                serde_json::json!({
                    "id": exception.exception_id,
                    "name": exception.name,
                    "deprecated": exception.is_deprecated,
                })
            })
            .collect();
        println!("{}", serde_json::to_string(&rows)?);
    } else {
        for exception in &exceptions {
            println!("{} {}", exception.exception_id, exception.name);
        }
        println!("\n{} exceptions found", exceptions.len());
    }
    Ok(())
}

fn cmd_exception_search(query: &str, limit: Option<usize>) -> anyhow::Result<()> {
    let dir = crate::provider::spdx_cache_dir()?;
    let index = spdx::SpdxExceptionIndex::load_with_cache(&dir)?;
    let needle = query.to_ascii_lowercase();
    let mut exceptions: Vec<_> = index
        .exceptions
        .iter()
        .filter(|exception| {
            exception
                .exception_id
                .to_ascii_lowercase()
                .contains(&needle)
                || exception.name.to_ascii_lowercase().contains(&needle)
        })
        .collect();
    exceptions.sort_by(|a, b| a.exception_id.cmp(&b.exception_id));
    if let Some(limit) = limit {
        exceptions.truncate(limit);
    }
    if crate::config::invocation().json {
        println!(
            "{}",
            serde_json::to_string(
                &exceptions
                    .iter()
                    .map(|exception| serde_json::json!({
                        "id": exception.exception_id,
                        "name": exception.name,
                        "deprecated": exception.is_deprecated,
                    }))
                    .collect::<Vec<_>>()
            )?
        );
    } else {
        for exception in &exceptions {
            println!("{} {}", exception.exception_id, exception.name);
        }
        println!("\n{} exceptions found", exceptions.len());
    }
    Ok(())
}

fn cmd_show(id: &str, exceptions: bool) -> anyhow::Result<()> {
    if id.eq_ignore_ascii_case("UNLICENSED") {
        anyhow::bail!("Unknown license ID: 'UNLICENSED'");
    }
    if exceptions {
        let dir = crate::provider::spdx_cache_dir()?;
        let index = spdx::SpdxExceptionIndex::load_with_cache(&dir)?;
        let exception = index
            .find(id)
            .ok_or_else(|| anyhow::anyhow!("Unknown SPDX exception ID: '{id}'"))?;
        if crate::config::invocation().json {
            println!(
                "{}",
                serde_json::json!({"id": exception.exception_id, "name": exception.name, "deprecated": exception.is_deprecated})
            );
        } else {
            println!("{} {}", exception.exception_id, exception.name);
        }
        return Ok(());
    }
    let provider = LicenseProvider::load()?;
    let info = provider.info(id)?;
    if crate::config::invocation().json {
        println!("{}", serde_json::json!({"id": info.id, "name": info.name}));
    } else {
        println!("{} {}", info.id, info.name);
    }
    Ok(())
}

fn cmd_add(
    ids: &[String],
    year: Option<String>,
    author: Option<String>,
    company: Option<String>,
    email: Option<String>,
    format: LicenseFormat,
    dry_run: bool,
    yes: bool,
) -> anyhow::Result<()> {
    if ids.is_empty() {
        anyhow::bail!("Pass at least one SPDX licence ID");
    }
    let config = crate::config::Config::load_effective()?;
    let provider = LicenseProvider::load()?;
    let author = resolution::resolve_author(author, Some(&config))?;
    let year = resolution::resolve_year(year, Some(&config));
    let mut planned = Vec::new();

    for requested in ids {
        if requested.eq_ignore_ascii_case("UNLICENSED") {
            anyhow::bail!("Unknown license ID: 'UNLICENSED'");
        }
        let info = provider.info(requested)?;
        let normalized = resolution::canonical_licence_id(requested, &info.id);
        let ctx = resolution::resolve_context(
            &normalized,
            Some(author.clone()),
            Some(year.clone()),
            company.clone(),
            email.clone(),
            Some(&config),
            &provider,
            &format,
        )?;
        let text = match &ctx.resolved.format {
            LicenseFormat::Md => template::render_markdown_with_context(
                &ctx.resolved.text,
                &template::render_context(
                    &ctx.year,
                    &ctx.author,
                    ctx.company.as_deref(),
                    ctx.email.as_deref(),
                ),
            )?,
            _ => template::render_with_context(
                &ctx.resolved.text,
                &template::render_context(
                    &ctx.year,
                    &ctx.author,
                    ctx.company.as_deref(),
                    ctx.email.as_deref(),
                ),
            )?,
        };
        let ext = ctx.resolved.format.to_string();
        let path = Path::new("LICENSES").join(format!("{normalized}.{ext}"));
        planned.push((info.name, path, text));
    }

    if !dry_run {
        let proceed =
            super::generate::confirm_proceed(yes, "Add these licence files? [y/N] ", false)?;
        if !proceed {
            emit_add(dry_run, true, &planned);
            return Ok(());
        }
        let fs = crate::fs::global_fs();
        fs.create_dir_all(Path::new("LICENSES"))?;
        for (_, path, text) in &planned {
            fs.write(path, text)
                .with_context(|| format!("could not write {}", path.display()))?;
        }
    }
    emit_add(dry_run, false, &planned);
    Ok(())
}

fn emit_add(dry_run: bool, aborted: bool, planned: &[(String, std::path::PathBuf, String)]) {
    if crate::config::invocation().json {
        let files: Vec<_> = planned
            .iter()
            .map(|(name, path, _)| {
                serde_json::json!({
                    "name": name,
                    "path": path.display().to_string(),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "dry_run": dry_run,
                "aborted": aborted,
                "files": files,
            })
        );
        return;
    }
    if aborted {
        println!("Aborted.");
        return;
    }
    for (name, path, _) in planned {
        if dry_run {
            println!("Would add {name} as {}", path.display());
        } else {
            println!("Added {name} as {}", path.display());
        }
    }
}
