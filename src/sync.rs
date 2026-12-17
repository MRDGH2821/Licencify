use anyhow::{Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::commands::generate::confirm_proceed;
use crate::fs::global_fs;
use crate::nested_config::SHARED_RELATIVE;

pub(crate) struct Planned {
    pub rel: String,
    pub contents: String,
    pub summary: String,
}

pub(crate) struct SyncPlan {
    pub updates: Vec<Planned>,
    pub blocked: Vec<String>,
    pub errors: Vec<String>,
}

struct Ann {
    paths: Vec<String>,
    precedence: Option<String>,
    copyrights: Vec<String>,
    licences: Vec<String>,
    settings: Vec<(String, String)>,
}

pub(crate) fn sync(dry_run: bool, yes: bool) -> Result<()> {
    let root = crate::config::Config::project_root()?.canonicalize()?;
    crate::nested_config::reject_legacy_tree(&root)?;
    let plan = plan_updates(&root, &[]);
    for error in &plan.errors {
        eprintln!("{error}");
    }
    emit(&plan, dry_run);
    if dry_run || plan.updates.is_empty() {
        if !plan.errors.is_empty() {
            anyhow::bail!("sync could not update every REUSE.toml");
        }
        return Ok(());
    }
    let proceed = confirm_proceed(yes, "Apply these synchronisation changes? [y/N] ", false)?;
    if !proceed {
        println!("Aborted.");
        return Ok(());
    }
    let mut failed = !plan.errors.is_empty();
    for update in &plan.updates {
        if let Err(error) = write_project_file(&root, &update.rel, &update.contents) {
            eprintln!("{error:#}");
            failed = true;
        }
    }
    if failed {
        anyhow::bail!("sync could not update every REUSE.toml");
    }
    Ok(())
}

pub(crate) fn plan_updates(root: &Path, pending: &[(String, String)]) -> SyncPlan {
    let mut plan = SyncPlan {
        updates: Vec::new(),
        blocked: Vec::new(),
        errors: Vec::new(),
    };
    let mut grouped: BTreeMap<String, Vec<Ann>> = BTreeMap::new();
    let files = match shared_configs(root) {
        Ok(files) => files,
        Err(error) => {
            plan.errors.push(error.to_string());
            return plan;
        }
    };
    for (rel, path) in files {
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => {
                plan.errors.push(format!("{rel}: unreadable configuration"));
                plan.blocked
                    .push(reuse_file(&crate::nested_config::covered_directory(&rel)));
                continue;
            }
        };
        let value = match toml::from_str::<toml::Value>(&text) {
            Ok(value) => value,
            Err(_) => {
                plan.errors.push(format!("{rel}: malformed configuration"));
                plan.blocked
                    .push(reuse_file(&crate::nested_config::covered_directory(&rel)));
                continue;
            }
        };
        match read_annotations(&value) {
            Ok(items) => grouped
                .entry(crate::nested_config::covered_directory(&rel))
                .or_default()
                .extend(items),
            Err(message) => {
                plan.errors.push(format!("{rel}: {message}"));
                plan.blocked
                    .push(reuse_file(&crate::nested_config::covered_directory(&rel)));
            }
        }
    }
    for (dir, items) in grouped {
        let reuse_rel = reuse_file(&dir);
        if plan.blocked.iter().any(|rel| rel == &reuse_rel) {
            continue;
        }
        match merge_dir(root, &reuse_rel, &items, pending) {
            Ok(None) => {}
            Ok(Some(update)) => plan.updates.push(update),
            Err(message) => {
                plan.errors.push(format!("{reuse_rel}: {message}"));
                plan.blocked.push(reuse_rel);
            }
        }
    }
    plan
}

fn merge_dir(
    root: &Path,
    reuse_rel: &str,
    items: &[Ann],
    pending: &[(String, String)],
) -> std::result::Result<Option<Planned>, String> {
    if let Some(message) = settings_conflict(items) {
        return Err(message);
    }
    let base = pending
        .iter()
        .find(|(rel, _)| rel == reuse_rel)
        .map(|(_, contents)| contents.clone())
        .or_else(|| std::fs::read_to_string(root.join(reuse_rel)).ok());
    let mut doc = match &base {
        Some(text) => text
            .parse::<toml_edit::DocumentMut>()
            .map_err(|_| "malformed REUSE.toml".to_string())?,
        None => {
            let mut doc = toml_edit::DocumentMut::new();
            doc.insert("version", toml_edit::value(1_i64));
            doc
        }
    };
    if doc.get("version").is_none() {
        doc.insert("version", toml_edit::value(1_i64));
    }
    let existing = base
        .as_deref()
        .map(read_reuse)
        .transpose()?
        .unwrap_or_default();
    let mut added = false;
    let mut header_copy = String::new();
    let mut header_licence = String::new();
    for item in items {
        if item.copyrights.is_empty() && item.licences.is_empty() {
            continue;
        }
        if header_copy.is_empty() {
            header_copy = item.copyrights.first().cloned().unwrap_or_default();
            header_licence = item.licences.first().cloned().unwrap_or_default();
        }
        if let Some(found) = existing.iter().find(|other| same_paths(other, item)) {
            if !same_spdx(found, item) {
                return Err(format!(
                    "REUSE declaration for `{}` conflicts",
                    item.paths.join(", ")
                ));
            }
            continue;
        }
        push_annotation(&mut doc, item)?;
        added = true;
    }
    if !added {
        return Ok(None);
    }
    Ok(Some(Planned {
        rel: reuse_rel.to_string(),
        contents: with_header(&doc.to_string(), &header_copy, &header_licence),
        summary: "synchronise REUSE.toml".to_string(),
    }))
}

fn settings_conflict(items: &[Ann]) -> Option<String> {
    for (index, item) in items.iter().enumerate() {
        for other in items.iter().skip(index + 1) {
            if same_paths(item, other) && item.settings != other.settings {
                return Some(format!(
                    "annotations.licencify for `{}` conflicts",
                    item.paths.join(", ")
                ));
            }
        }
    }
    None
}

fn same_paths(left: &Ann, right: &Ann) -> bool {
    set_of(&left.paths) == set_of(&right.paths)
}

fn same_spdx(left: &Ann, right: &Ann) -> bool {
    precedence(left) == precedence(right)
        && set_of(&left.copyrights) == set_of(&right.copyrights)
        && set_of(&left.licences) == set_of(&right.licences)
}

fn precedence(item: &Ann) -> &str {
    item.precedence.as_deref().unwrap_or("closest")
}

fn set_of(values: &[String]) -> BTreeSet<&str> {
    values.iter().map(String::as_str).collect()
}

fn read_reuse(text: &str) -> std::result::Result<Vec<Ann>, String> {
    let value =
        toml::from_str::<toml::Value>(text).map_err(|_| "malformed REUSE.toml".to_string())?;
    read_annotations(&value)
}

fn read_annotations(value: &toml::Value) -> std::result::Result<Vec<Ann>, String> {
    let Some(items) = value.get("annotations") else {
        return Ok(Vec::new());
    };
    let Some(items) = items.as_array() else {
        return Err("annotations must be an array".to_string());
    };
    let mut annotations = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let Some(table) = item.as_table() else {
            return Err(format!("annotation {index} is not a table"));
        };
        let paths = string_list(table.get("path"))?;
        if paths.is_empty() {
            return Err(format!("annotation {index} is missing path"));
        }
        annotations.push(Ann {
            paths,
            precedence: table
                .get("precedence")
                .and_then(toml::Value::as_str)
                .map(str::to_string),
            copyrights: string_list(table.get("SPDX-FileCopyrightText"))?,
            licences: string_list(table.get("SPDX-License-Identifier"))?,
            settings: settings_of(table.get("licencify")),
        });
    }
    Ok(annotations)
}

fn settings_of(value: Option<&toml::Value>) -> Vec<(String, String)> {
    let Some(table) = value.and_then(toml::Value::as_table) else {
        return Vec::new();
    };
    let mut pairs: Vec<(String, String)> = table
        .iter()
        .map(|(key, value)| (key.clone(), scalar(value)))
        .collect();
    pairs.sort();
    pairs
}

fn scalar(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => text.clone(),
        toml::Value::Boolean(flag) => flag.to_string(),
        toml::Value::Integer(number) => number.to_string(),
        other => other.to_string(),
    }
}

fn string_list(value: Option<&toml::Value>) -> std::result::Result<Vec<String>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(toml::Value::String(text)) => Ok(vec![text.clone()]),
        Some(toml::Value::Array(items)) => {
            let mut texts = Vec::new();
            for item in items {
                let Some(text) = item.as_str() else {
                    return Err("SPDX annotation values must be strings".to_string());
                };
                texts.push(text.to_string());
            }
            Ok(texts)
        }
        Some(_) => Err("annotation path and SPDX values must be strings".to_string()),
    }
}

fn push_annotation(
    doc: &mut toml_edit::DocumentMut,
    item: &Ann,
) -> std::result::Result<(), String> {
    if !doc.contains_key("annotations") {
        doc.insert(
            "annotations",
            toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()),
        );
    }
    let array = doc
        .get_mut("annotations")
        .and_then(toml_edit::Item::as_array_of_tables_mut)
        .ok_or_else(|| "annotations must be an array of tables".to_string())?;
    let mut table = toml_edit::Table::new();
    insert_strings(&mut table, "path", &item.paths);
    if let Some(precedence) = &item.precedence {
        table.insert("precedence", toml_edit::value(precedence));
    }
    insert_strings(&mut table, "SPDX-FileCopyrightText", &item.copyrights);
    insert_strings(&mut table, "SPDX-License-Identifier", &item.licences);
    array.push(table);
    Ok(())
}

fn insert_strings(table: &mut toml_edit::Table, key: &str, values: &[String]) {
    if values.is_empty() {
        return;
    }
    if values.len() == 1 {
        table.insert(key, toml_edit::value(&values[0]));
        return;
    }
    let mut array = toml_edit::Array::new();
    for value in values {
        array.push(value);
    }
    table.insert(key, toml_edit::Item::Value(toml_edit::Value::Array(array)));
}

fn with_header(body: &str, copyright: &str, licence: &str) -> String {
    let has_notice = body.lines().any(|line| {
        line.contains("SPDX-FileCopyrightText:") || line.contains("SPDX-License-Identifier:")
    });
    if has_notice || copyright.is_empty() || licence.is_empty() {
        return body.to_string();
    }
    format!("# SPDX-FileCopyrightText: {copyright}\n# SPDX-License-Identifier: {licence}\n{body}")
}

fn shared_configs(root: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut builder = ignore::WalkBuilder::new(root);
    builder
        .standard_filters(false)
        .hidden(false)
        .parents(false)
        .follow_links(false)
        .filter_entry(|entry| entry.file_name().to_str() != Some(".git"));
    let mut files = Vec::new();
    for entry in builder.build() {
        let entry = entry.context("could not list the project")?;
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(root)
            .unwrap_or(entry.path())
            .to_string_lossy()
            .replace('\\', "/");
        if is_shared_config(&rel) {
            files.push((rel, entry.path().to_path_buf()));
        }
    }
    files.sort();
    Ok(files)
}

fn is_shared_config(rel: &str) -> bool {
    if rel
        .rsplit('/')
        .next()
        .is_some_and(|name| name.ends_with(".local.toml"))
    {
        return false;
    }
    SHARED_RELATIVE
        .iter()
        .any(|name| rel == *name || rel.ends_with(&format!("/{name}")))
}

fn reuse_file(dir: &str) -> String {
    if dir.is_empty() {
        "REUSE.toml".to_string()
    } else {
        format!("{dir}/REUSE.toml")
    }
}

fn emit(plan: &SyncPlan, dry_run: bool) {
    if crate::config::invocation().json {
        let changes: Vec<_> = plan
            .updates
            .iter()
            .map(|update| {
                serde_json::json!({
                    "path": update.rel,
                    "summary": update.summary,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "dry_run": dry_run,
                "changes": changes,
                "errors": plan.errors,
            })
        );
        return;
    }
    if plan.updates.is_empty() && plan.errors.is_empty() {
        println!("No changes.");
        return;
    }
    for update in &plan.updates {
        println!("{}: {}", update.rel, update.summary);
    }
}

fn write_project_file(root: &Path, rel: &str, contents: &str) -> Result<()> {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        global_fs()
            .create_dir_all(parent)
            .with_context(|| format!("could not create {}", parent.display()))?;
    }
    global_fs()
        .write(&path, contents)
        .with_context(|| format!("could not write {rel}"))
}
