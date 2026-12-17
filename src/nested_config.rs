use anyhow::{Context, Result, bail};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use crate::config::{self, Config};
use crate::fs::global_fs;

pub(crate) const SHARED_RELATIVE: &[&str] = &[
    "licencify.toml",
    ".licencify.toml",
    ".config/licencify.toml",
    ".config/.licencify.toml",
    ".config/licencify/config.toml",
];

/// Directory a shared config covers. Files under `.config` cover its parent.
pub(crate) fn covered_directory(config_rel: &str) -> String {
    let mut dir = match config_rel.rfind('/') {
        Some(index) => config_rel[..index].to_string(),
        None => String::new(),
    };
    if dir.rsplit('/').next() == Some("licencify") {
        dir = match dir.rfind('/') {
            Some(index) => dir[..index].to_string(),
            None => String::new(),
        };
    }
    if dir.rsplit('/').next() == Some(".config") {
        dir = match dir.rfind('/') {
            Some(index) => dir[..index].to_string(),
            None => String::new(),
        };
    }
    dir
}

const DEFAULT_KEYS: &[&str] = &[
    "author",
    "company",
    "email",
    "licence",
    "format",
    "year",
    "basename",
    "update-readme",
    "update-manifest",
];

const ANNOTATION_KEYS: &[&str] = &[
    "company",
    "email",
    "year",
    "format",
    "basename",
    "update-readme",
    "update-manifest",
];

const TOP_KEYS: &[&str] = &[
    "version",
    "licencify-version",
    "ignore-patterns",
    "default",
    "template",
    "annotations",
];

const ANN_KEYS: &[&str] = &[
    "path",
    "precedence",
    "SPDX-FileCopyrightText",
    "SPDX-License-Identifier",
    "SPDX-FileComment",
    "licencify",
];

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[schemars(
    title = "Licencify Config",
    description = "Version 1 project configuration. licencify.toml extends REUSE.toml."
)]
pub struct VersionedConfig {
    #[schemars(description = "Config schema version. Must be 1.")]
    pub version: i64,

    #[serde(rename = "licencify-version")]
    #[schemars(description = "Licencify extension version. Must be 1.")]
    pub licencify_version: i64,

    #[serde(default, rename = "ignore-patterns")]
    #[schemars(description = "Project-relative patterns to ignore")]
    pub ignore_patterns: Option<Vec<String>>,

    #[serde(default)]
    #[schemars(description = "Default values for licence creation")]
    pub default: VersionedDefault,

    #[schemars(description = "Template configuration")]
    pub template: Option<config::TemplateConfig>,

    #[schemars(description = "Path annotations extending REUSE [[annotations]]")]
    pub annotations: Option<Vec<Annotation>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct VersionedDefault {
    #[schemars(description = "Copyright holder name for licence files")]
    pub author: Option<String>,
    #[schemars(description = "Company name for proprietary notices")]
    pub company: Option<String>,
    #[schemars(description = "Contact email for proprietary notices")]
    pub email: Option<String>,
    #[serde(rename = "licence")]
    #[schemars(description = "Default SPDX licence expression")]
    pub license: Option<String>,
    #[schemars(description = "Output format for licence files")]
    pub format: Option<String>,
    #[schemars(description = "Override copyright year (YYYY)")]
    pub year: Option<String>,
    #[schemars(description = "Primary licence filename basename")]
    pub basename: Option<String>,
    #[serde(rename = "update-readme")]
    #[schemars(description = "Automatically update README with license badge")]
    pub update_readme: Option<bool>,
    #[serde(rename = "update-manifest")]
    #[schemars(description = "Update package manifests")]
    pub update_manifest: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Annotation {
    pub path: PathPattern,
    pub precedence: Option<Precedence>,
    #[serde(default, rename = "SPDX-FileCopyrightText")]
    pub copyright: Option<OneOrMany>,
    #[serde(default, rename = "SPDX-License-Identifier")]
    pub license: Option<OneOrMany>,
    #[serde(default, rename = "SPDX-FileComment")]
    pub comment: Option<String>,
    pub licencify: Option<AnnotationSettings>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum PathPattern {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Precedence {
    Closest,
    Aggregate,
    Override,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct AnnotationSettings {
    #[schemars(description = "Company name override for this path")]
    pub company: Option<String>,
    #[schemars(description = "Contact email override for this path")]
    pub email: Option<String>,
    #[schemars(description = "Copyright year override for this path")]
    pub year: Option<String>,
    #[schemars(description = "Output format override for this path")]
    pub format: Option<String>,
    #[schemars(description = "Primary licence filename basename override")]
    pub basename: Option<String>,
    #[serde(rename = "update-readme")]
    pub update_readme: Option<bool>,
    #[serde(rename = "update-manifest")]
    pub update_manifest: Option<bool>,
}

pub(crate) fn schema_json() -> Result<String> {
    let mut json = serde_json::to_string_pretty(&schemars::schema_for!(VersionedConfig))
        .context("Failed to serialize JSON schema")?;
    json.push('\n');
    Ok(json)
}

pub(crate) fn directory_has_shared_config(dir: &Path) -> bool {
    let fs = global_fs();
    SHARED_RELATIVE
        .iter()
        .any(|rel| fs.exists(&dir.join(rel)) || fs.exists(&dir.join(local_relative(rel))))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Global,
    Shared,
    Local,
}

struct SourceFile {
    path: PathBuf,
    covered: PathBuf,
    role: Role,
    value: toml::Value,
}

struct ReadyFile {
    path: PathBuf,
    covered: PathBuf,
    role: Role,
    parsed: VersionedConfig,
}

#[derive(Clone, Default)]
struct Settings {
    company: Option<String>,
    email: Option<String>,
    year: Option<String>,
    format: Option<String>,
    basename: Option<String>,
    update_readme: Option<bool>,
    update_manifest: Option<bool>,
}

#[derive(Clone, Default)]
struct Piece {
    copyrights: Vec<String>,
    copyrights_set: bool,
    licences: Vec<String>,
    licences_set: bool,
    settings: Settings,
}

#[derive(Clone, Default)]
struct Defaults {
    author: Option<String>,
    company: Option<String>,
    email: Option<String>,
    licence: Option<String>,
    format: Option<String>,
    year: Option<String>,
    basename: Option<String>,
    update_readme: Option<bool>,
    update_manifest: Option<bool>,
    ignore: Vec<String>,
    template_paths: Vec<String>,
    sources: Vec<(String, String)>,
}

struct Resolved {
    global: Option<PathBuf>,
    shared: Vec<PathBuf>,
    local: Vec<PathBuf>,
    defaults: Defaults,
    effect: Piece,
    matched: bool,
    queried_path: bool,
}

enum Slot {
    Default,
    Ignore,
    TemplatePaths,
    Annotation,
}

pub(crate) fn get(key: &str, path: Option<&str>) -> Result<()> {
    let resolved = resolve(path)?;
    emit_sources(&resolved.defaults);
    let known = known_key(key);
    let printed = known.then(|| resolved.lookup(key)).flatten();
    if config::invocation().json {
        println!(
            "{}",
            serde_json::json!({
                "key": key,
                "value": printed.as_ref().map(Printed::json).unwrap_or(serde_json::Value::Null),
            })
        );
    } else if known {
        println!(
            "{}",
            printed
                .as_ref()
                .map(Printed::text)
                .unwrap_or_else(|| "(not set)".to_string())
        );
    }
    if !known {
        config::warn(format!("unknown config key `{key}`; ignored"));
    }
    Ok(())
}

pub(crate) fn list(path: Option<&str>) -> Result<()> {
    let resolved = resolve(path)?;
    emit_sources(&resolved.defaults);
    if config::invocation().json {
        println!("{}", resolved.to_json());
        return Ok(());
    }
    let global = Config::global_path()?;
    println!(
        "Global config: {} {}",
        if resolved.global.is_some() {
            "✓"
        } else {
            "✗"
        },
        resolved.global.as_ref().unwrap_or(&global).display()
    );
    if resolved.shared.is_empty() {
        println!(
            "Project config: ✗ {}",
            default_shared_path(&Config::project_root()?).display()
        );
    } else {
        for path in &resolved.shared {
            println!("Project config: ✓ {}", path.display());
        }
    }
    if resolved.local.is_empty() {
        println!("Local config: ✗");
    } else {
        for path in &resolved.local {
            println!("Local config: ✓ {}", path.display());
        }
    }
    println!("[default]");
    print!("{}", defaults_toml(&resolved.defaults));
    if !resolved.defaults.ignore.is_empty() {
        println!(
            "ignore-patterns = {}",
            serde_json::to_string(&resolved.defaults.ignore).unwrap_or_default()
        );
    }
    if !resolved.defaults.template_paths.is_empty() {
        println!(
            "template.paths = {}",
            serde_json::to_string(&resolved.defaults.template_paths).unwrap_or_default()
        );
    }
    Ok(())
}

pub(crate) fn set_value(
    key: &str,
    raw_value: &str,
    annotation: Option<&str>,
    local: bool,
    global_target: bool,
) -> Result<bool> {
    if key.contains('_')
        || matches!(
            key,
            "licence_file_name" | "licence_name" | "license_file_name" | "license_name"
        )
    {
        bail!("Invalid config value: rejected key `{key}`");
    }
    let slot = match (annotation, key) {
        (Some(_), key) if ANNOTATION_KEYS.contains(&key) => Slot::Annotation,
        (Some(_), _) => {
            bail!("Invalid config value: `{key}` cannot be set on [annotations.licencify]")
        }
        (None, "ignore-patterns") => Slot::Ignore,
        (None, "template.paths") => Slot::TemplatePaths,
        (None, key) if DEFAULT_KEYS.contains(&key) => Slot::Default,
        _ => {
            config::warn(format!("unknown config key `{key}`; ignored"));
            return Ok(false);
        }
    };
    if global_target && !matches!(slot, Slot::Default | Slot::TemplatePaths) {
        bail!("global config cannot contain {key}");
    }
    if let Some(pattern) = annotation {
        validate_pattern(pattern)
            .with_context(|| format!("Invalid config value: annotation path {pattern:?}"))?;
    }
    let item = assignment_item(key, raw_value)?;

    let root = Config::project_root()?;
    let focus = focus_directory(&root, None)?;
    let files = discover(&root, &focus, false)?;
    let ready = guard_ready(&files)?;

    let destination = if global_target {
        Config::global_path()?
    } else if local {
        local_destination(&root, &focus)?
    } else {
        nearest_shared(&root, &focus)?.unwrap_or_else(|| default_shared_path(&root))
    };

    if !global_target
        && !local
        && let Some(mask) = masking_local(&ready, key, annotation)
    {
        config::warn(format!(
            "local override masks `{key}`; left {} unchanged",
            mask.display()
        ));
    } else if global_target && let Some(mask) = masking_local(&ready, key, annotation) {
        config::warn(format!(
            "local override masks `{key}`; left {} unchanged",
            mask.display()
        ));
    }

    write_assignment(&destination, key, item, annotation, &slot)?;
    Ok(true)
}

pub(crate) fn migrate(dry_run: bool, yes: bool, json: bool) -> Result<()> {
    let root = Config::project_root()?;
    let files = discover(&root, "", true)?;
    let mut reports = Vec::new();
    for file in &files {
        match classify(file)? {
            Class::Versioned(_) => {}
            Class::Legacy => {
                let allow_spdx = file.role == Role::Shared;
                let (body, unpreserved) = migrate_value(&file.value, allow_spdx, file.role)?;
                let text = format!("#:schema {}\n\n{body}", Config::SCHEMA_URL);
                reports.push((file.path.clone(), text, unpreserved));
            }
        }
    }
    let confirmation_required = !dry_run && !reports.is_empty() && !yes;
    if confirmation_required && (config::invocation().no_input || !std::io::stdin().is_terminal()) {
        return Err(crate::runtime::usage(
            "Refusing to migrate without confirmation. Re-run with --yes, or use --dry-run to preview.",
        ));
    }
    let write = if confirmation_required {
        confirm()?
    } else {
        !dry_run && yes && !reports.is_empty()
    };
    if write {
        for (path, text, _) in &reports {
            if let Some(parent) = path.parent() {
                global_fs().create_dir_all(parent)?;
            }
            global_fs()
                .write(path, text)
                .with_context(|| format!("Failed to write config file: {}", path.display()))?;
        }
    }
    if json {
        let files = reports
            .iter()
            .map(|(path, _, unpreserved)| {
                serde_json::json!({
                    "path": path.display().to_string(),
                    "unpreserved": unpreserved,
                })
            })
            .collect::<Vec<_>>();
        println!(
            "{}",
            serde_json::json!({ "dry_run": dry_run, "files": files })
        );
        return Ok(());
    }
    if reports.is_empty() {
        println!("No configuration needs migration");
        return Ok(());
    }
    for (path, text, unpreserved) in &reports {
        println!(
            "{} {}",
            if write { "Migrated" } else { "Would migrate" },
            path.display()
        );
        println!("{text}");
        for item in unpreserved {
            println!("cannot preserve: {item}");
        }
    }
    Ok(())
}

fn confirm() -> Result<bool> {
    eprint!("Apply migration now? [y/N] ");
    let _ = std::io::Write::flush(&mut std::io::stderr());
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(matches!(line.trim(), "y" | "Y" | "yes" | "Yes"))
}

fn resolve(path: Option<&str>) -> Result<Resolved> {
    let root = Config::project_root()?;
    let focus = focus_directory(&root, path)?;
    let files = discover(&root, &focus, false)?;
    let ready = guard_ready(&files)?;
    let dirs = directories_down_to(&root, &focus);
    let mut defaults = Defaults::default();
    for file in ready.iter().filter(|file| file.role == Role::Global) {
        apply_defaults(&mut defaults, &file.parsed, &file.path);
    }
    for file in chain_files(&ready, &dirs, Role::Shared) {
        apply_defaults(&mut defaults, &file.parsed, &file.path);
    }
    for file in chain_files(&ready, &dirs, Role::Local) {
        apply_defaults(&mut defaults, &file.parsed, &file.path);
    }
    let mut effect = Piece::default();
    let mut matched = false;
    if path.is_some() {
        let project_rel = normalize_query(path.unwrap_or_default())?;
        let shared = resolve_layer(&ready, &dirs, Role::Shared, &root, &project_rel);
        let local = resolve_layer(&ready, &dirs, Role::Local, &root, &project_rel);
        apply_piece(&mut effect, &shared);
        apply_piece(&mut effect, &local);
        matched = shared.matched || local.matched;
    }
    Ok(Resolved {
        global: ready
            .iter()
            .find(|file| file.role == Role::Global)
            .map(|file| file.path.clone()),
        shared: ready
            .iter()
            .filter(|file| file.role == Role::Shared)
            .map(|file| file.path.clone())
            .collect(),
        local: ready
            .iter()
            .filter(|file| file.role == Role::Local)
            .map(|file| file.path.clone())
            .collect(),
        defaults,
        effect,
        matched,
        queried_path: path.is_some(),
    })
}

fn known_key(key: &str) -> bool {
    DEFAULT_KEYS.contains(&key)
        || matches!(
            key,
            "ignore-patterns"
                | "template.paths"
                | "SPDX-FileCopyrightText"
                | "SPDX-License-Identifier"
        )
}

enum Printed {
    Text(String),
    Bool(bool),
    List(Vec<String>),
}

impl Printed {
    fn text(&self) -> String {
        match self {
            Printed::Text(value) => value.clone(),
            Printed::Bool(value) => value.to_string(),
            Printed::List(values) => serde_json::to_string(values).unwrap_or_else(|_| "[]".into()),
        }
    }

    fn json(&self) -> serde_json::Value {
        match self {
            Printed::Text(value) => serde_json::Value::String(value.clone()),
            Printed::Bool(value) => serde_json::Value::Bool(*value),
            Printed::List(values) => serde_json::json!(values),
        }
    }
}

impl Resolved {
    fn lookup(&self, key: &str) -> Option<Printed> {
        let ann = self.queried_path && self.matched;
        match key {
            "author" => self.defaults.author.clone().map(Printed::Text),
            "company" => picked(
                ann,
                self.effect.settings.company.clone(),
                self.defaults.company.clone(),
            )
            .map(Printed::Text),
            "email" => picked(
                ann,
                self.effect.settings.email.clone(),
                self.defaults.email.clone(),
            )
            .map(Printed::Text),
            "licence" => licence_printed(ann, &self.effect, self.defaults.licence.as_deref()),
            "format" => picked(
                ann,
                self.effect.settings.format.clone(),
                self.defaults.format.clone(),
            )
            .map(Printed::Text),
            "year" => picked(
                ann,
                self.effect.settings.year.clone(),
                self.defaults.year.clone(),
            )
            .map(Printed::Text),
            "basename" => picked(
                ann,
                self.effect.settings.basename.clone(),
                self.defaults.basename.clone(),
            )
            .map(Printed::Text),
            "update-readme" => picked_bool(
                ann,
                self.effect.settings.update_readme,
                self.defaults.update_readme,
            )
            .map(Printed::Bool),
            "update-manifest" => picked_bool(
                ann,
                self.effect.settings.update_manifest,
                self.defaults.update_manifest,
            )
            .map(Printed::Bool),
            "ignore-patterns" => Some(Printed::List(self.defaults.ignore.clone())),
            "template.paths" => Some(Printed::List(self.defaults.template_paths.clone())),
            "SPDX-FileCopyrightText" if ann && self.effect.copyrights_set => {
                Some(Printed::List(self.effect.copyrights.clone()))
            }
            "SPDX-License-Identifier" if ann && self.effect.licences_set => {
                Some(Printed::List(self.effect.licences.clone()))
            }
            _ => None,
        }
    }

    fn to_json(&self) -> serde_json::Value {
        let annotation = if self.queried_path {
            serde_json::json!({
                "licences": self.effect.licences,
                "copyrights": self.effect.copyrights,
                "licencify": settings_json(&self.effect.settings),
                "matched": self.matched,
            })
        } else {
            serde_json::Value::Null
        };
        serde_json::json!({
            "default": {
                "author": self.defaults.author,
                "company": self.defaults.company,
                "email": self.defaults.email,
                "licence": self.defaults.licence,
                "format": self.defaults.format,
                "year": self.defaults.year,
                "basename": self.defaults.basename,
                "update-readme": self.defaults.update_readme,
                "update-manifest": self.defaults.update_manifest,
            },
            "ignore-patterns": self.defaults.ignore,
            "template-paths": self.defaults.template_paths,
            "annotation": annotation,
        })
    }
}

fn picked(use_ann: bool, ann: Option<String>, default: Option<String>) -> Option<String> {
    if use_ann { ann.or(default) } else { default }
}

fn picked_bool(use_ann: bool, ann: Option<bool>, default: Option<bool>) -> Option<bool> {
    if use_ann { ann.or(default) } else { default }
}

fn licence_printed(use_ann: bool, effect: &Piece, default: Option<&str>) -> Option<Printed> {
    if use_ann && effect.licences_set {
        return Some(if effect.licences.len() == 1 {
            Printed::Text(effect.licences[0].clone())
        } else {
            Printed::List(effect.licences.clone())
        });
    }
    default.map(|value| Printed::Text(value.to_string()))
}

fn settings_json(settings: &Settings) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    if let Some(value) = &settings.company {
        map.insert("company".into(), serde_json::Value::String(value.clone()));
    }
    if let Some(value) = &settings.email {
        map.insert("email".into(), serde_json::Value::String(value.clone()));
    }
    if let Some(value) = &settings.year {
        map.insert("year".into(), serde_json::Value::String(value.clone()));
    }
    if let Some(value) = &settings.format {
        map.insert("format".into(), serde_json::Value::String(value.clone()));
    }
    if let Some(value) = &settings.basename {
        map.insert("basename".into(), serde_json::Value::String(value.clone()));
    }
    if let Some(value) = settings.update_readme {
        map.insert("update-readme".into(), serde_json::Value::Bool(value));
    }
    if let Some(value) = settings.update_manifest {
        map.insert("update-manifest".into(), serde_json::Value::Bool(value));
    }
    serde_json::Value::Object(map)
}

fn defaults_toml(defaults: &Defaults) -> String {
    let mut table = toml::map::Map::new();
    let mut insert = |key: &str, value: Option<&str>| {
        if let Some(value) = value {
            table.insert(key.to_string(), toml::Value::String(value.to_string()));
        }
    };
    insert("author", defaults.author.as_deref());
    insert("company", defaults.company.as_deref());
    insert("email", defaults.email.as_deref());
    insert("licence", defaults.licence.as_deref());
    insert("format", defaults.format.as_deref());
    insert("year", defaults.year.as_deref());
    insert("basename", defaults.basename.as_deref());
    let mut root = toml::map::Map::new();
    if let Some(value) = defaults.update_readme {
        table.insert("update-readme".into(), toml::Value::Boolean(value));
    }
    if let Some(value) = defaults.update_manifest {
        table.insert("update-manifest".into(), toml::Value::Boolean(value));
    }
    root.insert("default".into(), toml::Value::Table(table));
    toml::to_string(&toml::Value::Table(root)).unwrap_or_default()
}

fn apply_defaults(defaults: &mut Defaults, file: &VersionedConfig, origin: &Path) {
    let over = &file.default;
    let origin = origin.display().to_string();
    set_text(
        &mut defaults.author,
        over.author.clone(),
        "author",
        &origin,
        &mut defaults.sources,
    );
    set_text(
        &mut defaults.company,
        over.company.clone(),
        "company",
        &origin,
        &mut defaults.sources,
    );
    set_text(
        &mut defaults.email,
        over.email.clone(),
        "email",
        &origin,
        &mut defaults.sources,
    );
    set_text(
        &mut defaults.licence,
        over.license
            .clone()
            .map(|value| normalize_proprietary(&value)),
        "licence",
        &origin,
        &mut defaults.sources,
    );
    set_text(
        &mut defaults.format,
        over.format.clone(),
        "format",
        &origin,
        &mut defaults.sources,
    );
    set_text(
        &mut defaults.year,
        over.year.clone(),
        "year",
        &origin,
        &mut defaults.sources,
    );
    set_text(
        &mut defaults.basename,
        over.basename.clone(),
        "basename",
        &origin,
        &mut defaults.sources,
    );
    if over.update_readme.is_some() {
        defaults.update_readme = over.update_readme;
        record_source(&mut defaults.sources, "update-readme", &origin);
    }
    if over.update_manifest.is_some() {
        defaults.update_manifest = over.update_manifest;
        record_source(&mut defaults.sources, "update-manifest", &origin);
    }
    if let Some(patterns) = &file.ignore_patterns {
        for pattern in patterns {
            if !defaults.ignore.iter().any(|existing| existing == pattern) {
                defaults.ignore.push(pattern.clone());
            }
        }
    }
    if let Some(paths) = file
        .template
        .as_ref()
        .and_then(|template| template.paths.clone())
    {
        defaults.template_paths = paths;
    }
}

fn set_text(
    slot: &mut Option<String>,
    value: Option<String>,
    field: &str,
    origin: &str,
    sources: &mut Vec<(String, String)>,
) {
    if value.is_some() {
        *slot = value;
        record_source(sources, field, origin);
    }
}

fn record_source(sources: &mut Vec<(String, String)>, field: &str, origin: &str) {
    sources.retain(|(name, _)| name != field);
    sources.push((field.to_string(), origin.to_string()));
}

fn emit_sources(defaults: &Defaults) {
    if !config::invocation().verbose {
        return;
    }
    for (field, origin) in &defaults.sources {
        eprintln!("setting {field}: {origin}");
    }
}

fn take(slot: &mut Option<String>, value: Option<String>) {
    if value.is_some() {
        *slot = value;
    }
}

fn focus_directory(root: &Path, path: Option<&str>) -> Result<String> {
    let cwd = std::env::current_dir().context("Could not determine current directory")?;
    let cwd_rel = config::relative_within_root(root, &cwd)?;
    let Some(path) = path else {
        return Ok(cwd_rel);
    };
    let query = normalize_query(path)?;
    let parent = match query.rsplit_once('/') {
        Some((dir, _)) => dir.to_string(),
        None => String::new(),
    };
    if parent.split('/').count() > cwd_rel.split('/').filter(|part| !part.is_empty()).count() {
        Ok(parent)
    } else {
        Ok(cwd_rel)
    }
}

fn normalize_query(path: &str) -> Result<String> {
    let path = path.trim().trim_start_matches("./");
    if path.is_empty() || path == "." {
        bail!("Invalid config value: path is empty");
    }
    validate_pattern(path)?;
    Ok(path.replace('\\', "/"))
}

fn directories_down_to(root: &Path, rel_dir: &str) -> Vec<PathBuf> {
    let mut dirs = vec![root.to_path_buf()];
    if rel_dir.is_empty() {
        return dirs;
    }
    let mut acc = root.to_path_buf();
    for part in rel_dir.split('/').filter(|part| !part.is_empty()) {
        acc.push(part);
        dirs.push(acc.clone());
    }
    dirs
}

fn chain_files<'a>(ready: &'a [ReadyFile], dirs: &[PathBuf], role: Role) -> Vec<&'a ReadyFile> {
    let mut out = Vec::new();
    for dir in dirs {
        for file in ready {
            if file.role == role && &file.covered == dir {
                out.push(file);
            }
        }
    }
    out
}

fn discover(root: &Path, focus: &str, whole_tree: bool) -> Result<Vec<SourceFile>> {
    let mut files = Vec::new();
    if let Some(path) = existing_file(&Config::global_path()?)
        && let Some(file) = read_source(&path, root, Role::Global)?
    {
        files.push(file);
    }
    let dirs = if whole_tree {
        let mut walked = Vec::new();
        walk_dirs(root, &mut walked);
        walked
    } else {
        directories_down_to(root, focus)
    };
    for dir in dirs {
        let (shared, local) = if dir == *root {
            root_pair(root)?
        } else {
            files_in(&dir)?
        };
        if let Some(path) = shared
            && let Some(file) = read_source(&path, &dir, Role::Shared)?
        {
            files.push(file);
        }
        if let Some(path) = local
            && let Some(file) = read_source(&path, &covered_for_local(&dir, root), Role::Local)?
        {
            files.push(file);
        }
    }
    Ok(files)
}

fn covered_for_local(dir: &Path, root: &Path) -> PathBuf {
    // A PRJ_CONFIG_HOME local file is discovered as the root pair, whose
    // directory argument is the project root. Nested locals cover `dir`.
    if dir == root {
        root.to_path_buf()
    } else {
        dir.to_path_buf()
    }
}

fn existing_file(path: &Path) -> Option<PathBuf> {
    global_fs().exists(path).then(|| path.to_path_buf())
}

fn walk_dirs(dir: &Path, out: &mut Vec<PathBuf>) {
    out.push(dir.to_path_buf());
    for child in global_fs().read_dir(dir) {
        let name = child.file_name().unwrap_or_default();
        if name == ".git" || name == "target" || name == "node_modules" {
            continue;
        }
        if is_real_dir(&child) {
            walk_dirs(&child, out);
        }
    }
}

fn is_real_dir(path: &Path) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(meta) => meta.file_type().is_dir(),
        Err(_) => !global_fs().read_dir(path).is_empty(),
    }
}

pub(crate) fn root_config_paths(root: &Path) -> Result<(Option<PathBuf>, Option<PathBuf>)> {
    root_pair(root)
}

fn root_pair(root: &Path) -> Result<(Option<PathBuf>, Option<PathBuf>)> {
    if let Some(home) = std::env::var_os("PRJ_CONFIG_HOME") {
        let (standard_shared, standard_local) = files_in(root)?;
        if let Some(masked) = standard_shared.as_ref().or(standard_local.as_ref()) {
            config::warn(format!(
                "PRJ_CONFIG_HOME ({}) masks standard root config {}",
                PathBuf::from(&home).display(),
                masked.display()
            ));
        }
        let shared = PathBuf::from(home).join("licencify/config.toml");
        let local = companion_path(&shared);
        let fs = global_fs();
        return Ok((
            fs.exists(&shared).then_some(shared),
            fs.exists(&local).then_some(local),
        ));
    }
    files_in(root)
}

fn files_in(dir: &Path) -> Result<(Option<PathBuf>, Option<PathBuf>)> {
    let fs = global_fs();
    let mut shared = Vec::new();
    let mut local = Vec::new();
    for rel in SHARED_RELATIVE {
        let shared_path = dir.join(rel);
        let local_path = dir.join(local_relative(rel));
        if fs.exists(&shared_path) {
            shared.push(shared_path);
        }
        if fs.exists(&local_path) {
            local.push(local_path);
        }
    }
    if shared.len() > 1 {
        bail!(
            "multiple shared configuration files in {}: {}",
            dir.display(),
            display_list(&shared)
        );
    }
    if local.len() > 1 {
        bail!(
            "multiple local configuration files in {}: {}",
            dir.display(),
            display_list(&local)
        );
    }
    if let (Some(shared_path), Some(local_path)) = (shared.first(), local.first())
        && companion_path(shared_path) != *local_path
    {
        bail!(
            "local configuration {} does not match shared {}",
            local_path.display(),
            shared_path.display()
        );
    }
    Ok((shared.pop(), local.pop()))
}

fn display_list(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn local_relative(shared_rel: &str) -> String {
    let path = Path::new(shared_rel);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(shared_rel);
    let local = format!("{}.local.toml", name.trim_end_matches(".toml"));
    path.with_file_name(local)
        .to_string_lossy()
        .replace('\\', "/")
}

fn companion_path(shared: &Path) -> PathBuf {
    let name = shared
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config.toml");
    shared.with_file_name(format!("{}.local.toml", name.trim_end_matches(".toml")))
}

fn default_shared_path(root: &Path) -> PathBuf {
    if let Some(home) = std::env::var_os("PRJ_CONFIG_HOME") {
        PathBuf::from(home).join("licencify/config.toml")
    } else {
        root.join(".config/licencify/config.toml")
    }
}

fn nearest_shared(root: &Path, focus: &str) -> Result<Option<PathBuf>> {
    let dirs = directories_down_to(root, focus);
    for dir in dirs.iter().rev() {
        let (shared, _) = if dir == root {
            root_pair(root)?
        } else {
            files_in(dir)?
        };
        if shared.is_some() {
            return Ok(shared);
        }
    }
    Ok(None)
}

fn local_destination(root: &Path, focus: &str) -> Result<PathBuf> {
    let shared = nearest_shared(root, focus)?.unwrap_or_else(|| default_shared_path(root));
    Ok(companion_path(&shared))
}

fn read_source(path: &Path, covered: &Path, role: Role) -> Result<Option<SourceFile>> {
    let Some(text) = global_fs().read_to_string(path) else {
        return Ok(None);
    };
    let value: toml::Value = toml::from_str(&text)
        .with_context(|| format!("Failed to parse config {}", path.display()))?;
    Ok(Some(SourceFile {
        path: path.to_path_buf(),
        covered: covered.to_path_buf(),
        role,
        value,
    }))
}

enum Class {
    Legacy,
    Versioned(VersionedConfig),
}

fn classify(file: &SourceFile) -> Result<Class> {
    let version = integer_key(&file.value, "version", &file.path)?;
    let licencify = integer_key(&file.value, "licencify-version", &file.path)?;
    if let Some(version) = version
        && version != 1
    {
        bail!("{}: unsupported version {version}", file.path.display());
    }
    if let Some(licencify) = licencify
        && licencify != 1
    {
        bail!(
            "{}: unsupported licencify-version {licencify}",
            file.path.display()
        );
    }
    let legacy = version.is_none()
        || file.value.get("subdirs").is_some()
        || file.value.get("scan").is_some()
        || has_additional(&file.value);
    if legacy {
        return Ok(Class::Legacy);
    }
    if licencify.is_none() {
        bail!("{}: requires licencify-version = 1", file.path.display());
    }
    if file.role == Role::Global {
        if file.value.get("annotations").is_some() {
            bail!(
                "{}: global config cannot contain [[annotations]]",
                file.path.display()
            );
        }
        if file.value.get("ignore-patterns").is_some() {
            bail!(
                "{}: global config cannot contain ignore-patterns",
                file.path.display()
            );
        }
    }
    if file.role == Role::Local && contains_spdx(&file.value) {
        bail!(
            "{}: local config cannot contain REUSE SPDX keys",
            file.path.display()
        );
    }
    reject_underscores(&file.value, &file.path)?;
    warn_unknown(&file.value, &file.path);
    precheck_annotations(&file.value, &file.path)?;
    let parsed: VersionedConfig = file
        .value
        .clone()
        .try_into()
        .with_context(|| format!("Invalid config value in {}", file.path.display()))?;
    validate_versioned(&parsed, &file.path)?;
    Ok(Class::Versioned(parsed))
}

fn integer_key(value: &toml::Value, key: &str, path: &Path) -> Result<Option<i64>> {
    match value.get(key) {
        None => Ok(None),
        Some(toml::Value::Integer(number)) => Ok(Some(*number)),
        Some(_) => bail!(
            "Invalid config value: {} {key} must be an integer",
            path.display()
        ),
    }
}

fn has_additional(value: &toml::Value) -> bool {
    value
        .get("default")
        .and_then(|default| default.get("additional-licences"))
        .is_some()
        || value
            .get("subdirs")
            .and_then(|subdirs| subdirs.as_array())
            .is_some_and(|entries| {
                entries
                    .iter()
                    .any(|entry| entry.get("additional-licences").is_some())
            })
}

fn contains_spdx(value: &toml::Value) -> bool {
    match value {
        toml::Value::Table(table) => table
            .iter()
            .any(|(key, child)| key.starts_with("SPDX-") || contains_spdx(child)),
        toml::Value::Array(items) => items.iter().any(contains_spdx),
        _ => false,
    }
}

fn reject_underscores(value: &toml::Value, path: &Path) -> Result<()> {
    match value {
        toml::Value::Table(table) => {
            for (key, child) in table {
                if key.contains('_')
                    || matches!(
                        key.as_str(),
                        "licence_file_name" | "licence_name" | "license_file_name" | "license_name"
                    )
                {
                    bail!(
                        "Invalid config value: {} rejected key `{key}`",
                        path.display()
                    );
                }
                reject_underscores(child, path)?;
            }
        }
        toml::Value::Array(items) => {
            for child in items {
                reject_underscores(child, path)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn warn_unknown(value: &toml::Value, path: &Path) {
    let Some(table) = value.as_table() else {
        return;
    };
    for key in table.keys() {
        if !TOP_KEYS.contains(&key.as_str()) {
            config::warn(format!("{}: unknown config key `{key}`", path.display()));
        }
    }
    warn_nested(table.get("default"), DEFAULT_KEYS, "default", path);
    warn_nested(table.get("template"), &["paths"], "template", path);
    if let Some(annotations) = table.get("annotations").and_then(toml::Value::as_array) {
        for (index, annotation) in annotations.iter().enumerate() {
            let Some(annotation) = annotation.as_table() else {
                continue;
            };
            for key in annotation.keys() {
                if !ANN_KEYS.contains(&key.as_str()) {
                    config::warn(format!(
                        "{}: unknown config key `annotations[{index}].{key}`",
                        path.display()
                    ));
                }
            }
            warn_nested(
                annotation.get("licencify"),
                ANNOTATION_KEYS,
                &format!("annotations[{index}].licencify"),
                path,
            );
        }
    }
}

fn warn_nested(value: Option<&toml::Value>, allowed: &[&str], label: &str, path: &Path) {
    let Some(table) = value.and_then(toml::Value::as_table) else {
        return;
    };
    for key in table.keys() {
        if !allowed.contains(&key.as_str()) {
            config::warn(format!(
                "{}: unknown config key `{label}.{key}`",
                path.display()
            ));
        }
    }
}

fn precheck_annotations(value: &toml::Value, path: &Path) -> Result<()> {
    let Some(annotations) = value.get("annotations").and_then(toml::Value::as_array) else {
        return Ok(());
    };
    for (index, annotation) in annotations.iter().enumerate() {
        let Some(table) = annotation.as_table() else {
            bail!(
                "Invalid config value: {} annotations[{index}] must be a table",
                path.display()
            );
        };
        if let Some(precedence) = table.get("precedence") {
            let Some(text) = precedence.as_str() else {
                bail!(
                    "Invalid config value: {} annotations[{index}].precedence",
                    path.display()
                );
            };
            if !matches!(text, "closest" | "aggregate" | "override") {
                bail!(
                    "Invalid config value: {} annotations[{index}].precedence = {text:?}",
                    path.display()
                );
            }
        }
        match table.get("path") {
            Some(toml::Value::String(pattern)) => validate_pattern(pattern)?,
            Some(toml::Value::Array(patterns)) => {
                if patterns.is_empty() {
                    bail!(
                        "Invalid config value: {} annotations[{index}].path is empty",
                        path.display()
                    );
                }
                for pattern in patterns {
                    let Some(pattern) = pattern.as_str() else {
                        bail!(
                            "Invalid config value: {} annotations[{index}].path",
                            path.display()
                        );
                    };
                    validate_pattern(pattern)?;
                }
            }
            _ => bail!(
                "Invalid config value: {} annotations[{index}].path is required",
                path.display()
            ),
        }
    }
    Ok(())
}

fn validate_pattern(pattern: &str) -> Result<()> {
    if pattern.is_empty() || pattern.starts_with('/') || pattern.split('/').any(|part| part == "..")
    {
        bail!("path {pattern:?} escapes the covered directory");
    }
    Ok(())
}

fn validate_versioned(file: &VersionedConfig, path: &Path) -> Result<()> {
    let index = needs_index(file)
        .then(crate::spdx::SpdxIndex::load)
        .transpose()?;
    validate_setting(
        file.default.license.as_deref(),
        file.default.format.as_deref(),
        file.default.year.as_deref(),
        file.default.basename.as_deref(),
        "[default]",
        path,
        index.as_ref(),
    )?;
    if let Some(annotations) = &file.annotations {
        for (i, annotation) in annotations.iter().enumerate() {
            if let Some(settings) = &annotation.licencify {
                validate_setting(
                    None,
                    settings.format.as_deref(),
                    settings.year.as_deref(),
                    settings.basename.as_deref(),
                    &format!("annotations[{i}].licencify"),
                    path,
                    index.as_ref(),
                )?;
            }
            if let Some(index) = &index {
                for licence in strings(annotation.license.as_ref()) {
                    if !valid_licence(&licence, index) {
                        bail!(
                            "Invalid config value: {} annotations[{i}].SPDX-License-Identifier = {licence:?}",
                            path.display()
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

fn needs_index(file: &VersionedConfig) -> bool {
    file.default.license.as_deref().is_some_and(|licence| {
        !licence.eq_ignore_ascii_case("proprietary") && !licence.starts_with("LicenseRef-")
    }) || file.annotations.iter().flatten().any(|annotation| {
        strings(annotation.license.as_ref())
            .into_iter()
            .any(|licence| {
                !licence.eq_ignore_ascii_case("proprietary") && !licence.starts_with("LicenseRef-")
            })
    })
}

fn validate_setting(
    licence: Option<&str>,
    format: Option<&str>,
    year: Option<&str>,
    basename: Option<&str>,
    label: &str,
    path: &Path,
    index: Option<&crate::spdx::SpdxIndex>,
) -> Result<()> {
    if let Some(value) = licence {
        let ok = !value.eq_ignore_ascii_case("UNLICENSED")
            && (value.eq_ignore_ascii_case("proprietary")
                || value.starts_with("LicenseRef-")
                || index.is_some_and(|index| index.find(value).is_some()));
        if !ok {
            bail!(
                "Invalid config value: {} {label}.licence = {value:?}",
                path.display()
            );
        }
    }
    if let Some(value) = format
        && !matches!(value, "txt" | "html" | "md")
    {
        bail!(
            "Invalid config value: {} {label}.format = {value:?}",
            path.display()
        );
    }
    if let Some(value) = year
        && (value.len() != 4 || !value.chars().all(|c| c.is_ascii_digit()))
    {
        bail!(
            "Invalid config value: {} {label}.year = {value:?}",
            path.display()
        );
    }
    if let Some(value) = basename
        && !matches!(
            value.to_ascii_lowercase().as_str(),
            "licence" | "license" | "copying"
        )
    {
        bail!(
            "Invalid config value: {} {label}.basename = {value:?}",
            path.display()
        );
    }
    Ok(())
}

fn valid_licence(value: &str, index: &crate::spdx::SpdxIndex) -> bool {
    !value.eq_ignore_ascii_case("UNLICENSED")
        && (value.eq_ignore_ascii_case("proprietary")
            || value.starts_with("LicenseRef-")
            || index.find(value).is_some())
}

pub(crate) fn reject_legacy_tree(root: &Path) -> Result<()> {
    walk_legacy(root, root)
}

fn walk_legacy(dir: &Path, root: &Path) -> Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return Ok(()),
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_name() == ".git" || entry.file_name() == "target" {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk_legacy(&path, root)?;
            continue;
        }
        if !kind.is_file() {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if !is_nested_config_rel(&rel) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        migration_required(&path, &text)?;
    }
    Ok(())
}

fn migration_required(path: &Path, text: &str) -> Result<()> {
    let Ok(value) = toml::from_str::<toml::Value>(text) else {
        return Ok(());
    };
    if !legacy_shape(&value) {
        return Ok(());
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let shared = !file_name.ends_with(".local.toml");
    let role = if shared { Role::Shared } else { Role::Local };
    let (body, unpreserved) = migrate_value(&value, shared, role)?;
    let mut preview = format!("Would migrate {}\n{body}\n", path.display());
    for item in unpreserved {
        preview.push_str(&format!("cannot preserve: {item}\n"));
    }
    bail!(
        "{preview}Configuration must be migrated before continuing. Run `licencify config migrate`."
    )
}

fn legacy_shape(value: &toml::Value) -> bool {
    value.get("version").is_none()
        || value.get("subdirs").is_some()
        || value.get("scan").is_some()
        || has_additional(value)
}

pub(crate) fn is_nested_config_rel(rel: &str) -> bool {
    SHARED_RELATIVE.iter().any(|name| {
        let local = local_relative(name);
        rel == *name
            || rel.ends_with(&format!("/{name}"))
            || rel == local
            || rel.ends_with(&format!("/{local}"))
    })
}

fn guard_ready(files: &[SourceFile]) -> Result<Vec<ReadyFile>> {
    let mut ready = Vec::new();
    let mut legacy = Vec::new();
    for file in files {
        match classify(file)? {
            Class::Legacy => legacy.push(file),
            Class::Versioned(parsed) => ready.push(ReadyFile {
                path: file.path.clone(),
                covered: file.covered.clone(),
                role: file.role,
                parsed,
            }),
        }
    }
    if legacy.is_empty() {
        return Ok(ready);
    }
    let mut preview = String::new();
    for file in &legacy {
        let allow_spdx = file.role == Role::Shared;
        let (body, unpreserved) = migrate_value(&file.value, allow_spdx, file.role)?;
        preview.push_str(&format!("Would migrate {}\n{body}\n", file.path.display()));
        for item in unpreserved {
            preview.push_str(&format!("cannot preserve: {item}\n"));
        }
    }
    bail!(
        "{preview}Configuration must be migrated before continuing. Run `licencify config migrate`."
    )
}

fn strings(value: Option<&OneOrMany>) -> Vec<String> {
    match value {
        None => Vec::new(),
        Some(OneOrMany::One(value)) => vec![value.clone()],
        Some(OneOrMany::Many(values)) => values.clone(),
    }
}

fn patterns(path: &PathPattern) -> Vec<&str> {
    match path {
        PathPattern::One(value) => vec![value.as_str()],
        PathPattern::Many(values) => values.iter().map(String::as_str).collect(),
    }
}

struct LayerEffect {
    piece: Piece,
    matched: bool,
}

fn resolve_layer(
    ready: &[ReadyFile],
    dirs: &[PathBuf],
    role: Role,
    root: &Path,
    project_rel: &str,
) -> LayerEffect {
    let mut events: Vec<(usize, Piece)> = Vec::new();
    let mut best_close: Option<(usize, usize, Piece)> = None;
    let mut best_override: Option<(usize, usize, Piece)> = None;
    let mut order = 0usize;
    for (depth, dir) in dirs.iter().enumerate() {
        for file in ready
            .iter()
            .filter(|file| file.role == role && &file.covered == dir)
        {
            let Some(relative) = path_inside(&file.covered, root, project_rel) else {
                continue;
            };
            let Some(annotations) = &file.parsed.annotations else {
                continue;
            };
            for annotation in annotations {
                if !patterns(&annotation.path)
                    .iter()
                    .any(|pattern| glob_match(pattern, &relative))
                {
                    continue;
                }
                order += 1;
                let piece = piece_from(annotation);
                match annotation.precedence.unwrap_or(Precedence::Closest) {
                    Precedence::Aggregate => events.push((order, piece)),
                    Precedence::Closest => {
                        let replace =
                            best_close
                                .as_ref()
                                .is_none_or(|(best_depth, best_order, _)| {
                                    depth > *best_depth
                                        || (depth == *best_depth && order > *best_order)
                                });
                        if replace {
                            best_close = Some((depth, order, piece));
                        }
                    }
                    Precedence::Override => {
                        let replace =
                            best_override
                                .as_ref()
                                .is_none_or(|(best_depth, best_order, _)| {
                                    depth < *best_depth
                                        || (depth == *best_depth && order > *best_order)
                                });
                        if replace {
                            best_override = Some((depth, order, piece));
                        }
                    }
                }
            }
        }
    }
    if let Some((_, _, piece)) = best_override {
        return LayerEffect {
            piece,
            matched: true,
        };
    }
    if let Some((_, order, piece)) = best_close {
        events.push((order, piece));
    }
    events.sort_by_key(|(order, _)| *order);
    if events.is_empty() {
        return LayerEffect {
            piece: Piece::default(),
            matched: false,
        };
    }
    let mut piece = Piece::default();
    for (_, event) in events {
        if event.copyrights_set {
            piece.copyrights.extend(event.copyrights);
            piece.copyrights_set = true;
        }
        if event.licences_set {
            piece.licences.extend(event.licences);
            piece.licences_set = true;
        }
        overlay_settings(&mut piece.settings, &event.settings);
    }
    LayerEffect {
        piece,
        matched: true,
    }
}

fn piece_from(annotation: &Annotation) -> Piece {
    let copyrights = strings(annotation.copyright.as_ref());
    let licences = strings(annotation.license.as_ref());
    Piece {
        copyrights_set: annotation.copyright.is_some(),
        licences_set: annotation.license.is_some(),
        copyrights,
        licences,
        settings: annotation
            .licencify
            .as_ref()
            .map(settings_from)
            .unwrap_or_default(),
    }
}

fn settings_from(settings: &AnnotationSettings) -> Settings {
    Settings {
        company: settings.company.clone(),
        email: settings.email.clone(),
        year: settings.year.clone(),
        format: settings.format.clone(),
        basename: settings.basename.clone(),
        update_readme: settings.update_readme,
        update_manifest: settings.update_manifest,
    }
}

fn overlay_settings(base: &mut Settings, over: &Settings) {
    take(&mut base.company, over.company.clone());
    take(&mut base.email, over.email.clone());
    take(&mut base.year, over.year.clone());
    take(&mut base.format, over.format.clone());
    take(&mut base.basename, over.basename.clone());
    if over.update_readme.is_some() {
        base.update_readme = over.update_readme;
    }
    if over.update_manifest.is_some() {
        base.update_manifest = over.update_manifest;
    }
}

fn apply_piece(base: &mut Piece, layer: &LayerEffect) {
    if !layer.matched {
        return;
    }
    if layer.piece.copyrights_set {
        base.copyrights = layer.piece.copyrights.clone();
        base.copyrights_set = true;
    }
    if layer.piece.licences_set {
        base.licences = layer.piece.licences.clone();
        base.licences_set = true;
    }
    overlay_settings(&mut base.settings, &layer.piece.settings);
}

fn path_inside(covered: &Path, root: &Path, project_rel: &str) -> Option<String> {
    let full = root.join(project_rel);
    let relative = full.strip_prefix(covered).ok()?;
    if relative.as_os_str().is_empty() {
        return None;
    }
    Some(relative.to_string_lossy().replace('\\', "/"))
}

fn glob_match(pattern: &str, path: &str) -> bool {
    fn rec(pattern: &[u8], text: &[u8]) -> bool {
        let mut pi = 0;
        let mut ti = 0;
        loop {
            if pi < pattern.len() && pattern[pi] == b'*' {
                let double = pi + 1 < pattern.len() && pattern[pi + 1] == b'*';
                if double {
                    pi += 2;
                    if pi < pattern.len() && pattern[pi] == b'/' {
                        pi += 1;
                    }
                    if pi == pattern.len() {
                        return true;
                    }
                    let mut k = ti;
                    loop {
                        if rec(&pattern[pi..], &text[k..]) {
                            return true;
                        }
                        if k >= text.len() {
                            return false;
                        }
                        k += 1;
                    }
                }
                pi += 1;
                let mut k = ti;
                loop {
                    if rec(&pattern[pi..], &text[k..]) {
                        return true;
                    }
                    if k >= text.len() || text[k] == b'/' {
                        return false;
                    }
                    k += 1;
                }
            }
            if pi == pattern.len() && ti == text.len() {
                return true;
            }
            if pi == pattern.len() || ti == text.len() || pattern[pi] != text[ti] {
                return false;
            }
            pi += 1;
            ti += 1;
        }
    }
    rec(pattern.as_bytes(), path.as_bytes())
}

fn assignment_item(key: &str, raw_value: &str) -> Result<toml_edit::Item> {
    let doc: toml_edit::DocumentMut = format!("value = {raw_value}\n")
        .parse()
        .with_context(|| format!("Invalid value for config key `{key}`"))?;
    let mut item = doc.get("value").cloned().context("Invalid TOML value")?;
    if key == "licence"
        && item
            .as_str()
            .is_some_and(|value| value.eq_ignore_ascii_case("proprietary"))
    {
        item = toml_edit::value("LicenseRef-Proprietary");
    }
    validate_item(key, &item)?;
    Ok(item)
}

fn validate_item(key: &str, item: &toml_edit::Item) -> Result<()> {
    match key {
        "author" | "company" | "email" => {
            item.as_str()
                .context(format!("Invalid config value: {key} must be a string"))?;
        }
        "licence" => {
            let value = item
                .as_str()
                .context("Invalid config value: licence must be a string")?;
            let ok = !value.eq_ignore_ascii_case("UNLICENSED")
                && (value.eq_ignore_ascii_case("proprietary")
                    || value.starts_with("LicenseRef-")
                    || crate::spdx::SpdxIndex::load()?.find(value).is_some());
            if !ok {
                bail!("Invalid config value: licence = {value:?}");
            }
        }
        "format" => {
            let value = item
                .as_str()
                .context("Invalid config value: format must be a string")?;
            if !matches!(value, "txt" | "html" | "md") {
                bail!("Invalid config value: format = {value:?}");
            }
        }
        "year" => {
            let value = item
                .as_str()
                .context("Invalid config value: year must be a string")?;
            if value.len() != 4 || !value.chars().all(|c| c.is_ascii_digit()) {
                bail!("Invalid config value: year = {value:?}");
            }
        }
        "basename" => {
            let value = item
                .as_str()
                .context("Invalid config value: basename must be a string")?;
            if !matches!(
                value.to_ascii_lowercase().as_str(),
                "licence" | "license" | "copying"
            ) {
                bail!("Invalid config value: basename = {value:?}");
            }
        }
        "update-readme" | "update-manifest" => {
            if item.as_bool().is_none() {
                bail!("Invalid config value: {key} must be a boolean");
            }
        }
        "ignore-patterns" | "template.paths" => {
            let array = item
                .as_array()
                .context(format!("Invalid config value: {key} must be an array"))?;
            if array.iter().any(|value| value.as_str().is_none()) {
                bail!("Invalid config value: {key} must be an array of strings");
            }
        }
        _ => {}
    }
    Ok(())
}

fn write_assignment(
    destination: &Path,
    key: &str,
    item: toml_edit::Item,
    annotation: Option<&str>,
    slot: &Slot,
) -> Result<()> {
    let fs = global_fs();
    let existing = fs.read_to_string(destination);
    let mut doc = match existing.as_deref() {
        Some(text) => text
            .parse::<toml_edit::DocumentMut>()
            .context("Failed to parse project config")?,
        None => toml_edit::DocumentMut::new(),
    };
    if existing.is_none() {
        doc.insert("version", toml_edit::value(1));
        doc.insert("licencify-version", toml_edit::value(1));
    }
    match slot {
        Slot::Default => {
            let table = ensure_table(&mut doc, "default")?;
            table.insert(key, item);
        }
        Slot::Ignore => {
            doc.insert("ignore-patterns", item);
        }
        Slot::TemplatePaths => {
            let table = ensure_table(&mut doc, "template")?;
            table.insert("paths", item);
        }
        Slot::Annotation => {
            let pattern = annotation.context("annotation path required")?;
            upsert_annotation(&mut doc, pattern, key, item)?;
        }
    }
    let output = if existing.is_none() {
        format!("#:schema {}\n\n{doc}", Config::SCHEMA_URL)
    } else {
        doc.to_string()
    };
    if let Some(parent) = destination.parent() {
        fs.create_dir_all(parent)
            .with_context(|| format!("Failed to create directory: {}", parent.display()))?;
    }
    fs.write(destination, &output)
        .with_context(|| format!("Failed to write config file: {}", destination.display()))
}

fn ensure_table<'a>(
    doc: &'a mut toml_edit::DocumentMut,
    key: &str,
) -> Result<&'a mut toml_edit::Table> {
    if !doc.contains_key(key) {
        doc.insert(key, toml_edit::Item::Table(toml_edit::Table::new()));
    }
    doc[key]
        .as_table_mut()
        .with_context(|| format!("`{key}` must be a table"))
}

fn upsert_annotation(
    doc: &mut toml_edit::DocumentMut,
    pattern: &str,
    key: &str,
    item: toml_edit::Item,
) -> Result<()> {
    if !doc.contains_key("annotations") {
        doc.insert(
            "annotations",
            toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()),
        );
    }
    let tables = doc["annotations"]
        .as_array_of_tables_mut()
        .context("`annotations` must be an array of tables")?;
    let index = (0..tables.len()).find(|index| {
        tables
            .get(*index)
            .and_then(|table| table.get("path"))
            .and_then(toml_edit::Item::as_str)
            == Some(pattern)
    });
    if let Some(index) = index {
        let table = tables.get_mut(index).context("Missing annotation table")?;
        if !table.contains_key("licencify") {
            table.insert("licencify", toml_edit::Item::Table(toml_edit::Table::new()));
        }
        table["licencify"]
            .as_table_mut()
            .context("`licencify` must be a table")?
            .insert(key, item);
    } else {
        let mut licencify = toml_edit::Table::new();
        licencify.insert(key, item);
        let mut table = toml_edit::Table::new();
        table.insert("path", toml_edit::value(pattern));
        table.insert("precedence", toml_edit::value("closest"));
        table.insert("licencify", toml_edit::Item::Table(licencify));
        tables.push(table);
    }
    Ok(())
}

fn masking_local(ready: &[ReadyFile], key: &str, annotation: Option<&str>) -> Option<PathBuf> {
    ready
        .iter()
        .rev()
        .find(|file| file.role == Role::Local && file_masks(&file.parsed, key, annotation))
        .map(|file| file.path.clone())
}

fn file_masks(file: &VersionedConfig, key: &str, annotation: Option<&str>) -> bool {
    if let Some(pattern) = annotation {
        return file.annotations.iter().flatten().any(|entry| {
            patterns(&entry.path).contains(&pattern)
                && entry
                    .licencify
                    .as_ref()
                    .is_some_and(|settings| settings_has(settings, key))
        });
    }
    match key {
        "ignore-patterns" => file.ignore_patterns.is_some(),
        "template.paths" => file
            .template
            .as_ref()
            .and_then(|template| template.paths.as_ref())
            .is_some(),
        "author" => file.default.author.is_some(),
        "company" => file.default.company.is_some(),
        "email" => file.default.email.is_some(),
        "licence" => file.default.license.is_some(),
        "format" => file.default.format.is_some(),
        "year" => file.default.year.is_some(),
        "basename" => file.default.basename.is_some(),
        "update-readme" => file.default.update_readme.is_some(),
        "update-manifest" => file.default.update_manifest.is_some(),
        _ => false,
    }
}

fn settings_has(settings: &AnnotationSettings, key: &str) -> bool {
    match key {
        "company" => settings.company.is_some(),
        "email" => settings.email.is_some(),
        "year" => settings.year.is_some(),
        "format" => settings.format.is_some(),
        "basename" => settings.basename.is_some(),
        "update-readme" => settings.update_readme.is_some(),
        "update-manifest" => settings.update_manifest.is_some(),
        _ => false,
    }
}

fn migrate_value(
    value: &toml::Value,
    allow_spdx: bool,
    role: Role,
) -> Result<(String, Vec<String>)> {
    let Some(table) = value.as_table() else {
        bail!("Invalid config value: configuration must be a table");
    };
    let mut unpreserved = Vec::new();
    let mut doc = toml_edit::DocumentMut::new();
    doc.insert("version", toml_edit::value(1));
    doc.insert("licencify-version", toml_edit::value(1));
    if let Some(default) = table.get("default").and_then(toml::Value::as_table) {
        let mut out = toml_edit::Table::new();
        for key in DEFAULT_KEYS {
            let Some(child) = default.get(*key) else {
                continue;
            };
            if *key == "licence" {
                let Some(text) = child.as_str() else {
                    unpreserved.push(format!("[default].licence = {child}"));
                    continue;
                };
                out.insert(key, toml_edit::value(normalize_proprietary(text)));
                continue;
            }
            out.insert(key, item_from_value(child)?);
        }
        if let Some(extra) = default.get("additional-licences") {
            unpreserved.push(format!("[default].additional-licences = {extra}"));
        }
        for key in default.keys() {
            if !DEFAULT_KEYS.contains(&key.as_str()) && key != "additional-licences" {
                unpreserved.push(format!("[default].{key}"));
            }
        }
        if !out.is_empty() {
            doc.insert("default", toml_edit::Item::Table(out));
        }
    }
    if let Some(template) = table.get("template") {
        doc.insert("template", item_from_value(template)?);
    }
    if let Some(patterns) = table.get("ignore-patterns") {
        if role == Role::Global {
            unpreserved.push("global config cannot contain ignore-patterns".into());
        } else {
            doc.insert("ignore-patterns", item_from_value(patterns)?);
        }
    }
    if let Some(scan) = table.get("scan") {
        if role == Role::Global {
            unpreserved.push("global config cannot contain [scan]".into());
        } else if let Some(exclude) = scan.get("exclude") {
            doc.insert("ignore-patterns", item_from_value(exclude)?);
        } else {
            unpreserved.push("[scan] has no exclude list".into());
        }
    }
    if table.get("subdirs").is_some() || table.get("annotations").is_some() {
        let mut annotations = toml_edit::ArrayOfTables::new();
        if let Some(existing) = table.get("annotations") {
            if allow_spdx {
                if let Some(array) = existing.as_array() {
                    for entry in array {
                        annotations.push(table_from_value(entry)?);
                    }
                }
            } else {
                unpreserved.push(
                    "local or global config cannot store [[annotations]] SPDX declarations".into(),
                );
            }
        }
        if role == Role::Global && table.get("subdirs").is_some() {
            unpreserved.push("global config cannot contain [[subdirs]]".into());
        } else if let Some(subdirs) = table.get("subdirs").and_then(toml::Value::as_array) {
            for (index, subdir) in subdirs.iter().enumerate() {
                if let Some(table) =
                    annotation_from_subdir(subdir, index, allow_spdx, &mut unpreserved)?
                {
                    annotations.push(table)
                }
            }
        }
        if !annotations.is_empty() {
            doc.insert("annotations", toml_edit::Item::ArrayOfTables(annotations));
        }
    }
    Ok((doc.to_string(), unpreserved))
}

fn annotation_from_subdir(
    subdir: &toml::Value,
    index: usize,
    allow_spdx: bool,
    unpreserved: &mut Vec<String>,
) -> Result<Option<toml_edit::Table>> {
    let Some(table) = subdir.as_table() else {
        unpreserved.push(format!("subdirs[{index}] is not a table"));
        return Ok(None);
    };
    let raw_path = table
        .get("path")
        .and_then(toml::Value::as_str)
        .unwrap_or("");
    let pattern = match annotation_pattern(raw_path) {
        Ok(pattern) => pattern,
        Err(error) => {
            unpreserved.push(format!("subdirs[{index}].path: {error}"));
            return Ok(None);
        }
    };
    let mut annotation = toml_edit::Table::new();
    annotation.insert("path", toml_edit::value(&pattern));
    annotation.insert("precedence", toml_edit::value("closest"));
    let mut licences = Vec::new();
    if let Some(licence) = table.get("licence").and_then(toml::Value::as_str) {
        licences.push(normalize_proprietary(licence));
    }
    if let Some(extra) = table
        .get("additional-licences")
        .and_then(toml::Value::as_array)
    {
        for licence in extra {
            if let Some(licence) = licence.as_str() {
                licences.push(normalize_proprietary(licence));
            } else {
                unpreserved.push(format!(
                    "subdirs[{index}].additional-licences entry {licence}"
                ));
            }
        }
    }
    if !licences.is_empty() {
        if allow_spdx {
            annotation.insert("SPDX-License-Identifier", strings_item(&licences));
        } else {
            unpreserved.push(format!(
                "subdirs[{index}] licence cannot be stored in a local file: {}",
                licences.join(", ")
            ));
        }
    }
    if let Some(author) = table.get("author").and_then(toml::Value::as_str) {
        if allow_spdx {
            annotation.insert("SPDX-FileCopyrightText", toml_edit::value(author));
        } else {
            unpreserved.push(format!(
                "subdirs[{index}].author cannot be stored in a local file: {author}"
            ));
        }
    }
    let mut licencify = toml_edit::Table::new();
    for key in ANNOTATION_KEYS {
        if let Some(value) = table.get(*key) {
            licencify.insert(key, item_from_value(value)?);
        }
    }
    if !licencify.is_empty() {
        annotation.insert("licencify", toml_edit::Item::Table(licencify));
    }
    for key in table.keys() {
        if key != "path"
            && key != "licence"
            && key != "author"
            && key != "additional-licences"
            && !ANNOTATION_KEYS.contains(&key.as_str())
        {
            unpreserved.push(format!("subdirs[{index}].{key}"));
        }
    }
    Ok(Some(annotation))
}

fn annotation_pattern(raw: &str) -> Result<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw == "." {
        return Ok("**".into());
    }
    if raw.contains('*') {
        validate_pattern(raw)?;
        return Ok(raw.replace('\\', "/"));
    }
    Ok(format!("{}/{}", config::normalize_subdir_path(raw)?, "**").replace("//", "/"))
}

fn normalize_proprietary(value: &str) -> String {
    if value.eq_ignore_ascii_case("proprietary") {
        "LicenseRef-Proprietary".into()
    } else {
        value.to_string()
    }
}

fn strings_item(values: &[String]) -> toml_edit::Item {
    if values.len() == 1 {
        toml_edit::value(&values[0])
    } else {
        let mut array = toml_edit::Array::new();
        for value in values {
            array.push(value.as_str());
        }
        toml_edit::Item::Value(toml_edit::Value::Array(array))
    }
}

fn item_from_value(value: &toml::Value) -> Result<toml_edit::Item> {
    let mut wrapper = toml::map::Map::new();
    wrapper.insert("v".into(), value.clone());
    let text =
        toml::to_string(&toml::Value::Table(wrapper)).context("Failed to render TOML value")?;
    let doc: toml_edit::DocumentMut = text.parse().context("Failed to parse TOML value")?;
    doc.get("v").cloned().context("Missing TOML value")
}

fn table_from_value(value: &toml::Value) -> Result<toml_edit::Table> {
    let item = item_from_value(value)?;
    match item {
        toml_edit::Item::Table(table) => Ok(table),
        toml_edit::Item::Value(toml_edit::Value::InlineTable(inline)) => Ok(inline.into_table()),
        _ => bail!("annotation is not a table"),
    }
}

#[cfg(test)]
mod tests {
    use super::glob_match;

    #[test]
    fn globs_match_star_and_double_star() {
        assert!(glob_match("**", "src/main.rs"));
        assert!(glob_match("*.rs", "main.rs"));
        assert!(!glob_match("*.rs", "src/main.rs"));
        assert!(glob_match("src/**", "src/main.rs"));
        assert!(!glob_match("src/**", "lib.rs"));
        assert!(glob_match("**/*.rs", "src/main.rs"));
    }
}
