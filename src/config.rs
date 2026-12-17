use anyhow::{Context, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};

use crate::fs::global_fs;

#[derive(Debug, Serialize, Deserialize, Clone, JsonSchema)]
#[schemars(
    title = "Licencify Config",
    description = "Configuration file for licencify"
)]
#[serde(default)]
#[derive(Default)]
pub struct Config {
    #[schemars(description = "Default values for licence creation")]
    pub default: DefaultConfig,

    #[schemars(description = "Template configuration")]
    pub template: Option<TemplateConfig>,
}

#[derive(Debug, Serialize, Deserialize, Default, Clone, JsonSchema)]
pub struct DefaultConfig {
    /// Copyright holder name (used as default author for licence files)
    #[schemars(description = "Copyright holder name for licence files")]
    pub author: Option<String>,

    /// Company name (defaults to author if not set)
    #[schemars(description = "Company name for proprietary notices")]
    pub company: Option<String>,

    /// Contact email address
    #[schemars(description = "Contact email for proprietary notices")]
    pub email: Option<String>,

    /// Default SPDX licence ID (e.g. MIT, Apache-2.0, proprietary)
    #[schemars(description = "Default SPDX licence identifier")]
    #[serde(rename = "licence")]
    pub license: Option<String>,
    /// Output format: txt or html
    #[schemars(description = "Output format for licence files")]
    pub format: Option<String>,

    /// Override copyright year instead of using current year
    #[schemars(description = "Override copyright year (YYYY)")]
    pub year: Option<String>,

    /// Primary licence filename basename: licence, license, or copying
    #[schemars(description = "Primary licence filename basename")]
    pub basename: Option<String>,

    /// Automatically update README with license badge on add/update
    #[schemars(description = "Automatically update README with license badge")]
    #[serde(rename = "update-readme")]
    pub update_readme: Option<bool>,

    /// Update package manifests
    #[schemars(description = "Update package manifests")]
    #[serde(rename = "update-manifest")]
    pub update_manifest: Option<bool>,
}
#[derive(Debug, Serialize, Deserialize, Default, Clone, JsonSchema)]
pub struct TemplateConfig {
    /// Custom template search paths (checked before built-in templates)
    #[schemars(description = "Custom template search paths")]
    pub paths: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct GlobalConfig {
    #[serde(default)]
    default: DefaultConfig,
    template: Option<TemplateConfig>,
}

/// Merge two configs: `overriding` values take priority over `base`.
/// Only `Some` values in `overriding` replace `base`.
fn merge(base: Config, overriding: Config) -> Config {
    Config {
        default: DefaultConfig {
            author: overriding.default.author.or(base.default.author),
            company: overriding.default.company.or(base.default.company),
            email: overriding.default.email.or(base.default.email),
            license: overriding.default.license.or(base.default.license),
            format: overriding.default.format.or(base.default.format),
            year: overriding.default.year.or(base.default.year),
            basename: overriding.default.basename.or(base.default.basename),
            update_readme: overriding
                .default
                .update_readme
                .or(base.default.update_readme),
            update_manifest: overriding
                .default
                .update_manifest
                .or(base.default.update_manifest),
        },
        template: match (base.template, overriding.template) {
            (Some(base_t), Some(over_t)) => {
                let paths = over_t.paths.or(base_t.paths);
                Some(TemplateConfig { paths })
            }
            (None, Some(t)) => Some(t),
            (Some(t), None) => Some(t),
            (None, None) => None,
        },
    }
}

/// Invocation options read by configuration loading and writes.
#[derive(Clone, Copy, Debug, Default)]
pub struct CliContext {
    pub verbose: bool,
    pub quiet: bool,
    pub yes: bool,
    pub no_input: bool,
    pub json: bool,
}

/// File and rule that supplied one effective setting. Values are omitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldSource {
    pub field: String,
    pub origin: String,
}

thread_local! {
    static CLI_CONTEXT: RefCell<CliContext> = const { RefCell::new(CliContext {
        verbose: false,
        quiet: false,
        yes: false,
        no_input: false,
        json: false,
    }) };
}

pub fn set_cli_context(context: CliContext) {
    CLI_CONTEXT.with(|slot| *slot.borrow_mut() = context);
}

fn cli_context() -> CliContext {
    CLI_CONTEXT.with(|slot| *slot.borrow())
}

pub(crate) fn invocation() -> CliContext {
    cli_context()
}

pub(crate) fn print_json_plan<'a>(
    dry_run: bool,
    changes: impl IntoIterator<Item = (&'a str, &'a str)>,
    errors: &[String],
) {
    let changes: Vec<_> = changes
        .into_iter()
        .map(|(path, summary)| {
            serde_json::json!({
                "path": path,
                "summary": summary,
            })
        })
        .collect();
    println!(
        "{}",
        serde_json::json!({
            "dry_run": dry_run,
            "changes": changes,
            "errors": errors,
        })
    );
}

pub(crate) fn warn(message: impl std::fmt::Display) {
    if cli_context().quiet {
        return;
    }
    eprintln!("Warning: {message}");
}

fn emit_diagnostic(line: &str) {
    if let Some(message) = line.strip_prefix("Warning: ") {
        warn(message);
    } else if !cli_context().quiet {
        eprintln!("{line}");
    }
}

pub fn format_setting_sources(sources: &[FieldSource]) -> Vec<String> {
    const ORDER: &[&str] = &[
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
    let mut lines = Vec::new();
    for field in ORDER {
        if let Some(source) = sources.iter().find(|source| source.field == *field) {
            lines.push(format!("{}: {}", source.field, source.origin));
        }
    }
    lines
}

pub(crate) fn normalize_subdir_path(raw: &str) -> Result<String> {
    let raw = raw.replace('\\', "/");
    let path = Path::new(&raw);
    if path.is_absolute() {
        anyhow::bail!("subdir path {raw:?} escapes the project root");
    }
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                if parts.pop().is_none() {
                    anyhow::bail!("subdir path {raw:?} escapes the project root");
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                anyhow::bail!("subdir path {raw:?} escapes the project root");
            }
        }
    }
    let normalized = parts.join("/");
    if normalized.is_empty() {
        anyhow::bail!("subdir path {raw:?} escapes the project root");
    }
    Ok(normalized)
}

pub(crate) fn relative_within_root(root: &Path, cwd: &Path) -> Result<String> {
    if let Some(relative) = strip_relative(root, cwd) {
        return Ok(relative);
    }
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let cwd = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    strip_relative(&root, &cwd).context("Current directory is outside the project root")
}

fn strip_relative(root: &Path, cwd: &Path) -> Option<String> {
    let relative = cwd.strip_prefix(root).ok()?;
    if relative.as_os_str().is_empty() {
        return Some(String::new());
    }
    let raw = relative.to_string_lossy().replace('\\', "/");
    normalize_subdir_path(&raw).ok()
}

fn child_config_warnings(root: &Path, cwd: &Path, root_config: &Path) -> Vec<String> {
    let Ok(relative) = cwd.strip_prefix(root) else {
        return Vec::new();
    };
    if relative.as_os_str().is_empty() {
        return Vec::new();
    }
    let mut warnings = Vec::new();
    let mut dir = root.to_path_buf();
    for component in relative.components() {
        dir.push(component);
        for name in [
            ".config/licencify/config.toml",
            ".config/licencify/config.local.toml",
            "licencify.toml",
            ".licencify.toml",
        ] {
            let path = dir.join(name);
            if global_fs().exists(&path) {
                warnings.push(format!(
                    "Warning: ignored child config {}; merge it into the root shared config {}",
                    path.display(),
                    root_config.display()
                ));
            }
        }
    }
    warnings
}

fn set_field<T: Clone>(
    slot: &mut Option<T>,
    incoming: &Option<T>,
    field: &str,
    origin: &str,
    sources: &mut Vec<FieldSource>,
) {
    if incoming.is_some() {
        *slot = incoming.clone();
        sources.retain(|source| source.field != field);
        sources.push(FieldSource {
            field: field.to_string(),
            origin: origin.to_string(),
        });
    }
}

fn overlay_default(
    base: &mut DefaultConfig,
    over: &DefaultConfig,
    origin: &str,
    sources: &mut Vec<FieldSource>,
) {
    set_field(&mut base.author, &over.author, "author", origin, sources);
    set_field(&mut base.company, &over.company, "company", origin, sources);
    set_field(&mut base.email, &over.email, "email", origin, sources);
    set_field(&mut base.license, &over.license, "licence", origin, sources);
    set_field(&mut base.format, &over.format, "format", origin, sources);
    set_field(&mut base.year, &over.year, "year", origin, sources);
    set_field(
        &mut base.basename,
        &over.basename,
        "basename",
        origin,
        sources,
    );
    set_field(
        &mut base.update_readme,
        &over.update_readme,
        "update-readme",
        origin,
        sources,
    );
    set_field(
        &mut base.update_manifest,
        &over.update_manifest,
        "update-manifest",
        origin,
        sources,
    );
}

fn licence_expression_ok(value: &str, index: Option<&crate::spdx::SpdxIndex>) -> bool {
    if value.eq_ignore_ascii_case("UNLICENSED") {
        return false;
    }
    let mut saw_id = false;
    let mut after_with = false;
    for token in value.split(|ch: char| ch.is_whitespace() || ch == '(' || ch == ')') {
        let token = token.trim().trim_matches('+');
        if token.is_empty() {
            continue;
        }
        if token.eq_ignore_ascii_case("WITH") {
            after_with = true;
            continue;
        }
        if token.eq_ignore_ascii_case("AND") || token.eq_ignore_ascii_case("OR") {
            after_with = false;
            continue;
        }
        if after_with {
            after_with = false;
            continue;
        }
        saw_id = true;
        let known = token.eq_ignore_ascii_case("proprietary")
            || token.starts_with("LicenseRef-")
            || index.is_some_and(|index| index.find(token).is_some());
        if !known {
            return false;
        }
    }
    saw_id
}

fn resolve_layers(
    global: &Config,
    shared: &Config,
    local: &Config,
) -> Result<(Config, Vec<FieldSource>)> {
    let mut sources = Vec::new();
    let mut default = DefaultConfig::default();
    overlay_default(
        &mut default,
        &global.default,
        "global config [default]",
        &mut sources,
    );
    overlay_default(
        &mut default,
        &shared.default,
        "shared config.toml [default]",
        &mut sources,
    );
    overlay_default(
        &mut default,
        &local.default,
        "local config.local.toml [default]",
        &mut sources,
    );
    let mut config = merge(merge(global.clone(), shared.clone()), local.clone());
    config.default = default;
    Ok((config, sources))
}

impl Config {
    pub const SCHEMA_URL: &'static str = env!("LICENCIFY_SCHEMA_URL");

    pub fn global_path() -> Result<PathBuf> {
        let dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(dirs::config_dir)
            .context("Could not determine config directory")?;
        Ok(dir.join("licencify/config.toml"))
    }

    pub fn project_path() -> Result<PathBuf> {
        Ok(Self::project_config_dir()?.join("config.toml"))
    }

    pub fn local_path() -> Result<PathBuf> {
        Ok(Self::project_config_dir()?.join("config.local.toml"))
    }

    fn project_config_dir() -> Result<PathBuf> {
        let root = Self::project_root()?;
        Ok(std::env::var_os("PRJ_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join(".config"))
            .join("licencify"))
    }

    pub(crate) fn project_root() -> Result<PathBuf> {
        let cwd = std::env::current_dir().context("Could not determine current directory")?;
        let explicit_root = std::env::var_os("PRJ_ROOT")
            .map(PathBuf::from)
            .map(|root| {
                anyhow::ensure!(root.is_absolute(), "PRJ_ROOT must be absolute");
                root.canonicalize().context("Could not resolve PRJ_ROOT")
            })
            .transpose()?;
        let (vcs_root, config_root) = if explicit_root.is_some() {
            (None, None)
        } else if let Some(root) = Self::vcs_root(&cwd) {
            (Some(root), None)
        } else {
            let mut found = None;
            for ancestor in cwd.ancestors() {
                if crate::nested_config::directory_has_shared_config(ancestor) {
                    found = Some(ancestor.to_path_buf());
                }
            }
            (None, found)
        };
        let cwd = if explicit_root.is_some() {
            cwd.canonicalize()
                .context("Could not resolve current directory")?
        } else {
            cwd
        };
        Self::select_project_root(&cwd, explicit_root, vcs_root, config_root)
    }

    fn vcs_root(cwd: &Path) -> Option<PathBuf> {
        cwd.ancestors()
            .find(|dir| Self::is_vcs_marker(dir))
            .map(Path::to_path_buf)
            .or_else(|| Self::git_worktree_root(cwd))
    }

    fn is_vcs_marker(dir: &Path) -> bool {
        dir.join(".git").exists()
            || dir.join(".hg").is_dir()
            || dir.join(".jj").is_dir()
            || dir.join(".fossil-settings").is_dir()
            || dir.join(".pijul").exists()
    }

    fn git_worktree_root(cwd: &Path) -> Option<PathBuf> {
        let output = std::process::Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .current_dir(cwd)
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let root = String::from_utf8(output.stdout).ok()?;
        let root = PathBuf::from(root.trim_end());
        root.is_absolute().then_some(root)
    }

    fn select_project_root(
        cwd: &Path,
        explicit_root: Option<PathBuf>,
        vcs_root: Option<PathBuf>,
        config_root: Option<PathBuf>,
    ) -> Result<PathBuf> {
        if let Some(root) = explicit_root {
            anyhow::ensure!(root.is_absolute(), "PRJ_ROOT must be absolute");
            anyhow::ensure!(
                cwd.starts_with(&root),
                "Current directory is outside PRJ_ROOT"
            );
            return Ok(root);
        }
        Ok(vcs_root
            .or(config_root)
            .unwrap_or_else(|| cwd.to_path_buf()))
    }

    fn warn_unknown(value: &toml::Value, path: &std::path::Path, global: bool) {
        let allowed_top = if global {
            &["default", "template", "version", "licencify-version"][..]
        } else {
            &[
                "default",
                "template",
                "version",
                "licencify-version",
                "ignore-patterns",
                "annotations",
            ][..]
        };
        if let Some(table) = value.as_table() {
            for key in table
                .keys()
                .filter(|key| !allowed_top.contains(&key.as_str()))
            {
                warn(format!("{}: unknown config key `{key}`", path.display()));
            }
            if let Some(default) = table.get("default").and_then(toml::Value::as_table) {
                for key in default.keys().filter(|key| {
                    ![
                        "author",
                        "company",
                        "email",
                        "licence",
                        "year",
                        "format",
                        "basename",
                        "update-readme",
                        "update-manifest",
                    ]
                    .contains(&key.as_str())
                }) {
                    warn(format!(
                        "{}: unknown config key `default.{key}`",
                        path.display()
                    ));
                }
            }
            if let Some(template) = table.get("template").and_then(toml::Value::as_table) {
                for key in template.keys().filter(|key| *key != "paths") {
                    warn(format!(
                        "{}: unknown config key `template.{key}`",
                        path.display()
                    ));
                }
            }
        }
    }

    fn read_config(path: &std::path::Path, global: bool) -> Result<Option<Self>> {
        let Some(text) = global_fs().read_to_string(path) else {
            return Ok(None);
        };
        let value: toml::Value = toml::from_str(&text)
            .with_context(|| format!("Failed to parse config {}", path.display()))?;
        Self::warn_unknown(&value, path, global);
        let config = if global {
            let parsed: GlobalConfig = value
                .try_into()
                .with_context(|| format!("Failed to parse config {}", path.display()))?;
            Self {
                default: parsed.default,
                template: parsed.template,
            }
        } else {
            value
                .try_into()
                .with_context(|| format!("Failed to parse config {}", path.display()))?
        };
        Self::validate(&config, path)?;
        Ok(Some(config))
    }

    fn validate(config: &Self, path: &Path) -> Result<()> {
        let needs_spdx_index = config.default.license.as_deref().is_some_and(|value| {
            !value.eq_ignore_ascii_case("proprietary")
                && !value.eq_ignore_ascii_case("LicenseRef-Proprietary")
        });
        let spdx_index = needs_spdx_index
            .then(crate::spdx::SpdxIndex::load)
            .transpose()?;
        Self::validate_values(
            config.default.license.as_deref(),
            config.default.format.as_deref(),
            config.default.year.as_deref(),
            config.default.basename.as_deref(),
            "[default]",
            path,
            spdx_index.as_ref(),
        )
    }

    fn validate_values(
        license: Option<&str>,
        format: Option<&str>,
        year: Option<&str>,
        basename: Option<&str>,
        key: &str,
        path: &Path,
        spdx_index: Option<&crate::spdx::SpdxIndex>,
    ) -> Result<()> {
        if let Some(value) = license {
            anyhow::ensure!(
                licence_expression_ok(value, spdx_index),
                "Invalid config value: {} {key}.licence = {:?}",
                path.display(),
                value
            );
        }
        if let Some(value) = format {
            anyhow::ensure!(
                ["txt", "html", "md"].contains(&value),
                "Invalid config value: {} {key}.format = {:?}",
                path.display(),
                value
            );
        }
        if let Some(value) = year {
            anyhow::ensure!(
                value.len() == 4 && value.chars().all(|c| c.is_ascii_digit()),
                "Invalid config value: {} {key}.year = {:?}",
                path.display(),
                value
            );
        }
        if let Some(value) = basename {
            anyhow::ensure!(
                ["licence", "license", "copying"].contains(&value.to_ascii_lowercase().as_str()),
                "Invalid config value: {} {key}.basename = {:?}",
                path.display(),
                value
            );
        }
        Ok(())
    }

    #[cfg(test)]
    fn load_project_with_paths(
        root: &std::path::Path,
        global_path: &Path,
        dir: &Path,
    ) -> Result<(Self, PathBuf)> {
        let global = Self::read_config(global_path, true)?.unwrap_or_default();
        let shared = Self::read_config(&dir.join("config.toml"), false)?.unwrap_or_default();
        let local = Self::read_config(&dir.join("config.local.toml"), false)?.unwrap_or_default();
        Ok((merge(merge(global, shared), local), root.to_path_buf()))
    }

    #[cfg(test)]
    fn resolve_from_dir(global_path: &Path, dir: &Path) -> Result<(Self, Vec<FieldSource>)> {
        let global = Self::read_config(global_path, true)?.unwrap_or_default();
        let shared = Self::read_config(&dir.join("config.toml"), false)?.unwrap_or_default();
        let local = Self::read_config(&dir.join("config.local.toml"), false)?.unwrap_or_default();
        resolve_layers(&global, &shared, &local)
    }

    pub fn load_effective() -> Result<Self> {
        let root = Self::project_root()?;
        let cwd = std::env::current_dir().context("Could not determine current directory")?;
        let (shared_path, local_path) = crate::nested_config::root_config_paths(&root)?;
        let anchor = shared_path.clone().unwrap_or(Self::project_path()?);
        for warning in child_config_warnings(&root, &cwd, &anchor) {
            emit_diagnostic(&warning);
        }
        let global = Self::read_config(&Self::global_path()?, true)?.unwrap_or_default();
        let shared = match &shared_path {
            Some(path) => Self::read_config(path, false)?.unwrap_or_default(),
            None => Self::default(),
        };
        let local = match &local_path {
            Some(path) => Self::read_config(path, false)?.unwrap_or_default(),
            None => Self::default(),
        };
        let (config, sources) = resolve_layers(&global, &shared, &local)?;
        if cli_context().verbose {
            for line in format_setting_sources(&sources) {
                eprintln!("setting {line}");
            }
        }
        Ok(config)
    }
    pub fn save_to_path(&self, path: &std::path::Path) -> Result<()> {
        let fs = global_fs();
        if let Some(parent) = path.parent() {
            fs.create_dir_all(parent)
                .with_context(|| format!("Failed to create directory: {}", parent.display()))?;
        }
        let doc: toml_edit::DocumentMut = toml::to_string_pretty(self)?
            .parse()
            .context("Failed to parse serialized config")?;
        let mut output = format!(
            "#:schema {}\n\nversion = 1\nlicencify-version = 1\n\n",
            Self::SCHEMA_URL
        );
        output.push_str(&doc.to_string());
        fs.write(path, &output)
            .with_context(|| format!("Failed to write config file: {}", path.display()))
    }
    pub fn basename_setting(&self) -> Option<&str> {
        self.default.basename.as_deref()
    }

    pub fn schema_json() -> Result<String> {
        crate::nested_config::schema_json()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::{FsGuard, MemFs};
    use std::sync::Arc;

    #[test]
    fn schema_json_is_valid_json() {
        let _: serde_json::Value = serde_json::from_str(&Config::schema_json().unwrap()).unwrap();
    }

    #[test]
    fn project_root_precedence_and_containment() {
        let cwd = Path::new("/work/repo/sub");
        assert_eq!(
            Config::select_project_root(
                cwd,
                Some(PathBuf::from("/work/repo")),
                Some(PathBuf::from("/git-root")),
                Some(PathBuf::from("/config-root")),
            )
            .unwrap(),
            PathBuf::from("/work/repo")
        );
        assert_eq!(
            Config::select_project_root(
                cwd,
                None,
                Some(PathBuf::from("/git-root")),
                Some(PathBuf::from("/config-root")),
            )
            .unwrap(),
            PathBuf::from("/git-root")
        );
        assert_eq!(
            Config::select_project_root(cwd, None, None, Some(PathBuf::from("/config-root")))
                .unwrap(),
            PathBuf::from("/config-root")
        );
        assert_eq!(
            Config::select_project_root(cwd, None, None, None).unwrap(),
            cwd.to_path_buf()
        );
        assert!(
            Config::select_project_root(cwd, Some(PathBuf::from("/outside")), None, None,).is_err()
        );
        assert!(
            Config::select_project_root(cwd, Some(PathBuf::from("relative")), None, None,).is_err()
        );
    }

    #[test]
    fn vcs_root_prefers_the_nearest_marker() {
        let parent = std::env::temp_dir().join(format!(
            "licencify-vcs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = parent.join("repo");
        let nested = root.join("src/mod");
        std::fs::create_dir_all(&nested).unwrap();
        let outside = parent.join("plain/nested");
        std::fs::create_dir_all(&outside).unwrap();

        assert_eq!(
            Config::vcs_root(&outside),
            Config::git_worktree_root(&outside)
        );

        for marker in [".hg", ".jj", ".fossil-settings"] {
            let path = root.join(marker);
            std::fs::create_dir_all(&path).unwrap();
            assert_eq!(
                Config::vcs_root(&nested).as_deref(),
                Some(root.as_path()),
                "{marker}"
            );
            std::fs::remove_dir_all(&path).unwrap();
        }

        std::fs::write(root.join(".pijul"), "pijul\n").unwrap();
        assert_eq!(Config::vcs_root(&nested).as_deref(), Some(root.as_path()));
        std::fs::remove_file(root.join(".pijul")).unwrap();

        std::fs::write(root.join(".git"), "gitdir: /tmp/elsewhere\n").unwrap();
        assert_eq!(Config::vcs_root(&nested).as_deref(), Some(root.as_path()));

        std::fs::create_dir_all(nested.join(".hg")).unwrap();
        assert_eq!(Config::vcs_root(&nested).as_deref(), Some(nested.as_path()));

        std::fs::remove_dir_all(&parent).unwrap();
    }

    #[test]
    fn config_default_is_empty() {
        assert!(Config::default().default.author.is_none());
    }

    #[test]
    fn project_load_merges_optional_global_then_shared() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new());
        crate::fs::set_global_fs(fs.clone());
        let root = PathBuf::from("/project");
        fs.write_file(
            "/user-config/licencify/config.toml",
            "[default]\nauthor = 'Global'\nyear = '2020'\n",
        );
        fs.write_file(
            "/project-config/licencify/config.toml",
            "[default]\nauthor = 'Project'\n",
        );
        let (config, _) = Config::load_project_with_paths(
            &root,
            Path::new("/user-config/licencify/config.toml"),
            Path::new("/project-config/licencify"),
        )
        .unwrap();
        assert_eq!(config.default.author.as_deref(), Some("Project"));
        assert_eq!(config.default.year.as_deref(), Some("2020"));
    }

    #[test]
    fn invalid_known_config_values_are_reported() {
        let invalid = [
            (
                "[default]\nlicence = 'not-an-spdx-id'\n",
                "default].licence",
            ),
            ("[default]\nformat = 'pdf'\n", "default].format"),
            ("[default]\nbasename = 'license.txt'\n", "default].basename"),
            (
                "[default]\nlicence = 'MIT AND not-an-spdx-id'\n",
                "default].licence",
            ),
        ];
        for (text, key) in invalid {
            let config: Config = toml::from_str(text).unwrap();
            let error = Config::validate(&config, Path::new("test.toml")).unwrap_err();
            assert!(error.to_string().contains(key), "{error}");
        }

        let config: Config = toml::from_str(
            "[default]\nlicence = 'MIT AND Apache-2.0'\nformat = 'md'\nbasename = 'license'\n",
        )
        .unwrap();
        assert!(Config::validate(&config, Path::new("test.toml")).is_ok());
    }

    #[test]
    fn legacy_root_config_is_not_loaded() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new());
        crate::fs::set_global_fs(fs.clone());
        fs.write_file("/project/licencify.toml", "[default]\nauthor = 'Legacy'\n");
        let (config, _) = Config::load_project_with_paths(
            Path::new("/project"),
            Path::new("/empty-global-config"),
            Path::new("/project/.config/licencify"),
        )
        .unwrap();
        assert!(config.default.author.is_none());
    }

    #[test]
    fn child_config_files_are_ignored_with_a_warning() {
        let _guard = FsGuard::new();
        let fs = Arc::new(MemFs::new());
        crate::fs::set_global_fs(fs.clone());
        fs.write_file(
            "/project/.config/licencify/config.toml",
            "[default]\nauthor = 'Root'\n",
        );
        fs.write_file(
            "/project/docs/.config/licencify/config.toml",
            "[default]\nauthor = 'Child'\n",
        );
        fs.write_file("/project/docs/api/.licencify.toml", "author = 'Nested'\n");
        let warnings = child_config_warnings(
            Path::new("/project"),
            Path::new("/project/docs/api"),
            Path::new("/project/.config/licencify/config.toml"),
        );
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(warnings[0].contains("ignored child config"));
        assert!(warnings[0].contains("docs/.config/licencify/config.toml"));
        assert!(warnings[0].contains("merge it into the root shared config"));
        assert!(warnings[1].contains(".licencify.toml"));
        let root_only = child_config_warnings(
            Path::new("/project"),
            Path::new("/project"),
            Path::new("/project/.config/licencify/config.toml"),
        );
        assert!(root_only.is_empty());
        let (config, _) = Config::resolve_from_dir(
            Path::new("/missing-global"),
            Path::new("/project/.config/licencify"),
        )
        .unwrap();
        assert_eq!(config.default.author.as_deref(), Some("Root"));
    }
}
