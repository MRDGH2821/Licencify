use std::cell::RefCell;
use std::path::{Path, PathBuf};

use crate::{
    cli::LicenseFormat, config::Config, fs::global_fs, licence_name::LicenceName, resolution,
    template,
};
use anyhow::Result;

thread_local! {
    static INIT_NOTES: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

struct InitReport {
    dry_run: bool,
}

impl InitReport {
    fn start(dry_run: bool) -> Self {
        if crate::config::invocation().json {
            INIT_NOTES.with(|slot| *slot.borrow_mut() = Some(Vec::new()));
        }
        Self { dry_run }
    }
}

impl Drop for InitReport {
    fn drop(&mut self) {
        let notes = INIT_NOTES.with(|slot| slot.borrow_mut().take());
        let Some(notes) = notes else {
            return;
        };
        println!(
            "{}",
            serde_json::json!({
                "dry_run": self.dry_run,
                "messages": notes,
            })
        );
    }
}

fn say(message: impl std::fmt::Display) {
    let message = message.to_string();
    let captured = INIT_NOTES.with(|slot| {
        if let Some(notes) = slot.borrow_mut().as_mut() {
            notes.push(message.clone());
            true
        } else {
            false
        }
    });
    if !captured {
        println!("{message}");
    }
}

pub fn cmd_init(
    paths: Vec<PathBuf>,
    update_manifest: Option<bool>,
    update_readme: Option<bool>,
    dry_run: bool,
    yes: bool,
) -> Result<()> {
    let _report = InitReport::start(dry_run);
    let fs = global_fs();
    let config_path = Config::project_path()?;
    ensure_shared_config(&*fs, &config_path, dry_run)?;

    let config = Config::load_effective()?;
    let selection = licence_selection(&config, &*fs, &annotation_source(&config_path)?);
    warn_conflicts(&*fs, &selection, &paths);
    if selection.ids.is_empty() {
        offer_reuse_sync(dry_run, yes)?;
        return Ok(());
    }

    let skip = offer_root_moves(&*fs, &selection, dry_run, yes)?;
    let bodies = licence_bodies(&config, &*fs, &selection, dry_run, &skip)?;
    if selection.single() {
        write_root_file(&config, &*fs, &selection.ids[0], &bodies, dry_run)?;
    }
    if crate::readme::readme_updates_enabled(update_readme, config.default.update_readme) {
        super::readme_cmd::cmd_readme_update(None, dry_run, true)?;
    }
    if update_manifest.unwrap_or(config.default.update_manifest.unwrap_or(false)) {
        update_package_manifests(&selection, dry_run)?;
    }
    offer_reuse_sync(dry_run, yes)?;
    Ok(())
}

fn ensure_shared_config(fs: &dyn crate::fs::Fs, config_path: &Path, dry_run: bool) -> Result<()> {
    if fs.exists(config_path) {
        say(format!(
            "Project config already exists: {}",
            config_path.display()
        ));
        return Ok(());
    }
    let root = Config::project_root()?;
    if let Some(existing) = other_shared_config(fs, &root, config_path) {
        say(format!(
            "Project config already exists: {}",
            existing.display()
        ));
        return Ok(());
    }
    if dry_run {
        say(format!(
            "Would create project config: {}",
            config_path.display()
        ));
        return Ok(());
    }
    Config::default().save_to_path(config_path)?;
    say(format!("Created project config: {}", config_path.display()));
    Ok(())
}

fn other_shared_config(fs: &dyn crate::fs::Fs, root: &Path, config_path: &Path) -> Option<PathBuf> {
    for rel in crate::nested_config::SHARED_RELATIVE {
        let candidate = root.join(rel);
        if candidate != config_path && fs.exists(&candidate) {
            return Some(candidate);
        }
    }
    None
}

struct Selection {
    ids: Vec<String>,
    compound: bool,
}

impl Selection {
    fn single(&self) -> bool {
        self.ids.len() == 1 && !self.compound
    }
}

fn licence_selection(config: &Config, fs: &dyn crate::fs::Fs, config_path: &Path) -> Selection {
    let mut selection = Selection {
        ids: Vec::new(),
        compound: false,
    };
    if let Some(licence) = config.default.license.as_deref() {
        selection.push_expression(licence);
    }
    if let Some(text) = fs.read_to_string(config_path)
        && let Ok(value) = toml::from_str::<toml::Value>(&text)
    {
        selection.push_annotations(&value);
    }
    selection
}

impl Selection {
    fn push_expression(&mut self, expression: &str) {
        let expression = expression.trim();
        if expression.is_empty() {
            return;
        }
        let mut after_with = false;
        for token in expression.split(|ch: char| ch.is_whitespace() || ch == '(' || ch == ')') {
            let token = token.trim().trim_matches('+');
            if token.is_empty() {
                continue;
            }
            if token.eq_ignore_ascii_case("WITH") {
                after_with = true;
                continue;
            }
            if token.eq_ignore_ascii_case("AND") || token.eq_ignore_ascii_case("OR") {
                self.compound = true;
                after_with = false;
                continue;
            }
            if after_with {
                continue;
            }
            self.push_id(token);
        }
    }

    fn push_id(&mut self, id: &str) {
        let id = canonical_id(id);
        if id.is_empty() || self.ids.iter().any(|existing| existing == &id) {
            return;
        }
        self.ids.push(id);
    }

    fn push_annotations(&mut self, value: &toml::Value) {
        let Some(items) = value.get("annotations").and_then(toml::Value::as_array) else {
            return;
        };
        for item in items {
            let Some(licence) = item.get("SPDX-License-Identifier") else {
                continue;
            };
            for text in toml_strings(licence) {
                self.push_expression(&text);
            }
        }
    }
}

fn toml_strings(value: &toml::Value) -> Vec<String> {
    match value {
        toml::Value::String(text) => vec![text.clone()],
        toml::Value::Array(items) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn canonical_id(id: &str) -> String {
    if resolution::is_proprietary_id(id) {
        "LicenseRef-Proprietary".to_string()
    } else {
        id.to_string()
    }
}

struct RootMove {
    from: PathBuf,
    to: PathBuf,
    id: String,
    text: String,
}

fn offer_root_moves(
    fs: &dyn crate::fs::Fs,
    selection: &Selection,
    dry_run: bool,
    yes: bool,
) -> Result<Vec<String>> {
    if selection.single() {
        return Ok(Vec::new());
    }
    let mut planned = Vec::new();
    for path in LicenceName::primary_variants() {
        if !fs.exists(&path) {
            continue;
        }
        let Some(text) = fs.read_to_string(&path) else {
            continue;
        };
        let Some(detected) = crate::detect::detect_license(&text) else {
            crate::config::warn(format!(
                "could not identify licence terms in {}; leaving it in place",
                path.display()
            ));
            continue;
        };
        let id = canonical_id(detected);
        if !selection.ids.iter().any(|known| known == &id) {
            crate::config::warn(format!(
                "{} looks like {id}, which is not a project licence; leaving it in place",
                path.display()
            ));
            continue;
        }
        let to = PathBuf::from(format!("LICENSES/{id}.txt"));
        if fs.exists(&to) {
            crate::config::warn(format!(
                "{} already exists; leaving {} in place",
                to.display(),
                path.display()
            ));
            continue;
        }
        planned.push(RootMove {
            from: path,
            to,
            id,
            text,
        });
    }
    for item in &planned {
        say(format!(
            "Would move {} to {}",
            item.from.display(),
            item.to.display()
        ));
    }
    if planned.is_empty() || dry_run {
        return Ok(planned.into_iter().map(|item| item.id).collect());
    }
    let proceed = super::generate::confirm_proceed(
        yes,
        "Move existing root licence texts into LICENSES/? [y/N] ",
        false,
    )?;
    if !proceed {
        say("Left root licence files in place.");
        return Ok(Vec::new());
    }
    fs.create_dir_all(Path::new("LICENSES"))?;
    let mut skip = Vec::new();
    for item in &planned {
        fs.write(&item.to, &item.text)?;
        fs.remove_file(&item.from)?;
        say(format!(
            "Moved {} to {}",
            item.from.display(),
            item.to.display()
        ));
        skip.push(item.id.clone());
    }
    Ok(skip)
}

fn licence_bodies(
    config: &Config,
    fs: &dyn crate::fs::Fs,
    selection: &Selection,
    dry_run: bool,
    skip: &[String],
) -> Result<Vec<(String, String)>> {
    let mut bodies = Vec::new();
    for id in &selection.ids {
        let dest = PathBuf::from(format!("LICENSES/{id}.txt"));
        if !fs.exists(&dest) && skip.iter().any(|item| item == id) {
            continue;
        }
        let body = if let Some(existing) = fs.read_to_string(&dest) {
            existing
        } else {
            let rendered = render_licence(config, id)?;
            if dry_run {
                say(format!("Would write {}", dest.display()));
            } else {
                fs.create_dir_all(Path::new("LICENSES"))?;
                fs.write(&dest, &rendered)?;
                say(format!("Created {}", dest.display()));
            }
            rendered
        };
        bodies.push((id.clone(), body));
    }
    Ok(bodies)
}

fn render_licence(config: &Config, id: &str) -> Result<String> {
    let author = config.default.author.clone().unwrap_or_default();
    let year = resolution::resolve_year(None, Some(config));
    let context = template::render_context(
        &year,
        &author,
        config.default.company.as_deref(),
        config.default.email.as_deref(),
    );
    let resolved = resolution::resolve_template(id, Some(config), None, &LicenseFormat::Txt)?;
    let mut text = template::render_with_context(&resolved.text, &context)?;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    Ok(text)
}

fn write_root_file(
    config: &Config,
    fs: &dyn crate::fs::Fs,
    id: &str,
    bodies: &[(String, String)],
    dry_run: bool,
) -> Result<()> {
    if crate::commands::generate::detect_primary(fs)?.is_some() {
        return Ok(());
    }
    let name = LicenceName::resolve(config.basename_setting());
    let path = PathBuf::from(name.as_str());
    let body = bodies
        .iter()
        .find(|(licence, _)| licence == id)
        .map(|(_, body)| body.clone())
        .unwrap_or_default();
    if dry_run {
        say(format!("Would write {}", path.display()));
        return Ok(());
    }
    fs.write(&path, &body)?;
    say(format!("Created {}", path.display()));
    Ok(())
}

pub(crate) struct ProjectLicences {
    pub ids: Vec<String>,
    pub single: bool,
}

fn annotation_source(fallback: &Path) -> Result<PathBuf> {
    let root = Config::project_root()?;
    let (shared, _) = crate::nested_config::root_config_paths(&root)?;
    Ok(shared.unwrap_or_else(|| fallback.to_path_buf()))
}

pub(crate) fn project_licences() -> Result<ProjectLicences> {
    let config = Config::load_effective()?;
    let path = annotation_source(&Config::project_path()?)?;
    let selection = licence_selection(&config, &*global_fs(), &path);
    let single = selection.single();
    Ok(ProjectLicences {
        ids: selection.ids,
        single,
    })
}

fn warn_conflicts(fs: &dyn crate::fs::Fs, selection: &Selection, paths: &[PathBuf]) {
    if selection.ids.is_empty() {
        return;
    }
    for (rel, expression) in file_declarations(fs) {
        if !path_selected(&rel, paths) || !expression_conflicts(&expression, selection) {
            continue;
        }
        crate::config::warn(format!(
            "{rel} has a conflicting licence declaration; skipping it. Run `licencify annotate --augment` or `--replace`"
        ));
    }
}

fn expression_conflicts(expression: &str, selection: &Selection) -> bool {
    let mut declared = Selection {
        ids: Vec::new(),
        compound: false,
    };
    declared.push_expression(expression);
    declared.ids.iter().any(|id| {
        !selection
            .ids
            .iter()
            .any(|known| known.eq_ignore_ascii_case(id))
    })
}

fn path_selected(rel: &str, paths: &[PathBuf]) -> bool {
    if paths.is_empty() {
        return true;
    }
    paths.iter().any(|path| {
        let path = path.to_string_lossy().replace('\\', "/");
        let path = path.trim_start_matches("./").trim_end_matches('/');
        rel == path || rel.starts_with(&format!("{path}/")) || path.starts_with(&format!("{rel}/"))
    })
}

fn file_declarations(fs: &dyn crate::fs::Fs) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut stack = vec![PathBuf::from(".")];
    while let Some(dir) = stack.pop() {
        for child in fs.read_dir(&dir) {
            let name = child
                .file_name()
                .and_then(|item| item.to_str())
                .unwrap_or("");
            if name.is_empty()
                || name == ".git"
                || name == "target"
                || name == "node_modules"
                || name == "LICENSES"
                || is_licence_filename(name)
            {
                continue;
            }
            if !fs.read_dir(&child).is_empty() {
                stack.push(child);
                continue;
            }
            let Some(text) = fs.read_to_string(&child) else {
                continue;
            };
            if text.len() > 500_000 || text.contains('\0') {
                continue;
            }
            let rel = child
                .to_string_lossy()
                .replace('\\', "/")
                .trim_start_matches("./")
                .to_string();
            for expression in spdx_expressions(&text) {
                found.push((rel.clone(), expression));
            }
        }
    }
    found.sort();
    found
}

fn is_licence_filename(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    stem == "LICENCE"
        || stem == "LICENSE"
        || stem == "COPYING"
        || stem.starts_with("LICENCE-")
        || stem.starts_with("LICENSE-")
        || stem.starts_with("COPYING-")
}

fn spdx_expressions(text: &str) -> Vec<String> {
    const TAG: &str = "SPDX-License-Identifier:";
    let mut expressions = Vec::new();
    for line in text.lines() {
        let Some(index) = line.find(TAG) else {
            continue;
        };
        let value = line[index + TAG.len()..]
            .trim()
            .trim_end_matches("*/")
            .trim()
            .trim_end_matches("-->")
            .trim();
        if !value.is_empty() {
            expressions.push(value.to_string());
        }
    }
    expressions
}

fn update_package_manifests(selection: &Selection, dry_run: bool) -> Result<()> {
    let Some(primary) = selection.ids.first() else {
        return Ok(());
    };
    if dry_run {
        say(format!("Would update package manifests for {primary}"));
        return Ok(());
    }
    let additional: Vec<String> = if selection.single() {
        Vec::new()
    } else {
        selection.ids.iter().skip(1).cloned().collect()
    };
    if !selection.single() && additional.is_empty() {
        anyhow::bail!(
            "refusing to guess a package licence expression for {}",
            selection.ids.join(", ")
        );
    }
    let updated = crate::project::update_manifest(primary, "", "", &additional)?;
    if !updated.is_empty() {
        say(format!("Updated: {}", updated.join(", ")));
    }
    Ok(())
}

/// `sync` reads the real disk. Skip it when unit tests have substituted an
/// in-memory filesystem, so `cargo test --lib` cannot rewrite this repository.
fn offer_reuse_sync(dry_run: bool, yes: bool) -> Result<()> {
    let root = Config::project_root()?;
    let marker = Config::project_path()?;
    if global_fs().exists(&marker) != marker.exists() {
        return Ok(());
    }
    let root = root.canonicalize().unwrap_or(root);
    let plan = crate::sync::plan_updates(&root, &[]);
    if plan.updates.is_empty() && plan.errors.is_empty() {
        return Ok(());
    }
    crate::sync::sync(dry_run, yes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::{FsGuard, MemFs};
    use std::sync::Arc;

    fn run() -> Result<()> {
        cmd_init(Vec::new(), None, None, false, false)
    }

    #[test]
    fn cmd_init_creates_project_config_with_schema_url() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new()) as Arc<dyn crate::fs::Fs>;
        crate::fs::set_global_fs(fs.clone());
        fs.write(
            std::path::Path::new("Cargo.toml"),
            "[package]\nname = \"test\"\n",
        )
        .unwrap();

        let result = run();
        assert!(result.is_ok());

        let path = Config::project_path().unwrap();
        assert!(fs.exists(&path));
        let content = fs.read_to_string(&path).unwrap();
        assert!(content.starts_with(&format!("#:schema {}\n\n", Config::SCHEMA_URL)));
    }

    #[test]
    fn cmd_init_does_not_overwrite_existing() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new()) as Arc<dyn crate::fs::Fs>;
        crate::fs::set_global_fs(fs.clone());
        fs.write(
            std::path::Path::new("Cargo.toml"),
            "[package]\nname = \"test\"\n",
        )
        .unwrap();

        let path = Config::project_path().unwrap();
        if let Some(parent) = path.parent() {
            fs.create_dir_all(parent).unwrap();
        }
        let original = "# custom config\n[default]\nauthor = \"Tester\"\n";
        fs.write(&path, original).unwrap();

        let result = run();
        assert!(result.is_ok());

        let content = fs.read_to_string(&path).unwrap();
        assert_eq!(content, original);
    }
}
