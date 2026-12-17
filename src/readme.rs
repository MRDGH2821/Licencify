use anyhow::{Result, anyhow};
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

use crate::fs::{Fs, global_fs};

/// README filenames to detect, ordered by preference.
const README_CANDIDATES: &[&str] = &[
    "README.md",
    "README.markdown",
    "README.rst",
    "README.txt",
    "README",
    "Readme.md",
    "readme.md",
];

/// CLI value wins when present; otherwise use configuration. Default is off.
pub fn readme_updates_enabled(cli: Option<bool>, configured: Option<bool>) -> bool {
    cli.or(configured).unwrap_or(false)
}

/// Find an existing README file in the project root.
pub fn find_readme(fs: &dyn Fs) -> Option<&'static str> {
    README_CANDIDATES
        .iter()
        .copied()
        .find(|name| fs.exists(Path::new(name)))
}

/// Shields.io badge that links to the licence file just written.
pub fn badge_markdown(spdx_id: &str, licence_file: &str) -> String {
    let encoded = spdx_id.replace(' ', "%20");
    format!("[![License](https://img.shields.io/badge/License-{encoded}-blue.svg)]({licence_file})")
}

/// Licence section that links to the licence file just written.
pub fn license_section(spdx_id: &str, licence_file: &str) -> String {
    format!(
        "## License\n\nThis project is licensed under the [{spdx_id}]({licence_file}) licence.\n"
    )
}

fn stale_manual_references(content: &str, readme_name: &str, licence_file: &str) -> Vec<String> {
    let visible = without_fences(content);
    let mut warnings = Vec::new();
    for target in link_targets().captures_iter(&visible) {
        let Some(name) = normalize_link_target(&target[1]) else {
            continue;
        };
        if !looks_like_primary(&name) || name == licence_file || same_file_name(&name, licence_file)
        {
            continue;
        }
        let warning = format!(
            "{readme_name} links to `{name}`, but the primary licence file is `{licence_file}`"
        );
        if !warnings.contains(&warning) {
            warnings.push(warning);
        }
    }
    warnings
}

fn same_file_name(link_name: &str, licence_file: &str) -> bool {
    Path::new(licence_file)
        .file_name()
        .and_then(|name| name.to_str())
        == Some(link_name)
}

fn normalize_link_target(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.starts_with('#') {
        return None;
    }
    let target = if let Some(inner) = raw.strip_prefix('<') {
        inner.split('>').next().unwrap_or(inner)
    } else {
        raw.split_whitespace().next().unwrap_or(raw)
    };
    if target.contains("://") {
        return None;
    }
    let target = target.split(['?', '#']).next().unwrap_or(target);
    let name = target.rsplit(['/', '\\']).next().unwrap_or(target);
    let name = name.strip_prefix("./").unwrap_or(name);
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn looks_like_primary(name: &str) -> bool {
    let stem = match name.rsplit_once('.') {
        Some((stem, ext))
            if matches!(
                ext.to_ascii_lowercase().as_str(),
                "txt" | "html" | "md" | "markdown" | "rst"
            ) =>
        {
            stem
        }
        _ => name,
    };
    matches!(
        stem.to_ascii_uppercase().as_str(),
        "LICENCE" | "LICENSE" | "COPYING"
    )
}

fn without_fences(content: &str) -> String {
    fenced_block().replace_all(content, "").into_owned()
}

fn managed_badge() -> &'static Regex {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"\[!\[Licen[cs]e\]\(https://img\.shields\.io/badge/Licen[cs]e-[^)\s]+-blue\.svg\)\]\([^)\s]+\)",
        )
        .expect("badge pattern")
    });
    &RE
}

fn managed_section() -> &'static Regex {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"## Licen[cs]e[ \t]*\r?\n\r?\nThis project is licensed under the \[[^\]]+\]\([^)\r\n]+\) licence\.[ \t]*\r?\n?",
        )
        .expect("section pattern")
    });
    &RE
}

fn licence_heading() -> &'static Regex {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?mi)^#{1,6}[ \t]+licen[cs]e[ \t]*$").expect("licence heading")
    });
    &RE
}

fn link_targets() -> &'static Regex {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\]\(([^)\n]+)\)").expect("markdown link"));
    &RE
}

const MANAGED_START: &str = "<!-- licencify:readme -->";
const MANAGED_END: &str = "<!-- /licencify:readme -->";

/// Result of checking or updating one README.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadmeStatus {
    pub path: Option<String>,
    pub drift: bool,
    pub changed: bool,
    pub dry_run: bool,
    pub warnings: Vec<String>,
}

/// Compare or update the managed licence section.
///
/// `write` stores the new text. A missing default README is left absent.
/// An explicit path that does not exist is an error.
pub fn sync_readme(
    explicit: Option<&Path>,
    ids: &[String],
    single: bool,
    dry_run: bool,
    write: bool,
) -> Result<ReadmeStatus> {
    let fs = global_fs();
    let Some(path) = resolve_readme(&*fs, explicit)? else {
        return Ok(ReadmeStatus {
            path: None,
            drift: false,
            changed: false,
            dry_run,
            warnings: Vec::new(),
        });
    };
    let name = path.display().to_string();
    let content = fs
        .read_to_string(&path)
        .ok_or_else(|| anyhow!("could not read {name}"))?;
    let block = managed_block(&*fs, ids, single);
    let updated = merge_block(&content, block.as_deref());
    let changed = updated != content;
    let link = linked_file(&*fs, ids, single);
    let warnings = stale_manual_references(&updated, &name, link.as_deref().unwrap_or(""));
    if write && !dry_run && changed {
        fs.write(&path, &updated)
            .map_err(|error| anyhow!("could not write {name}: {error}"))?;
    }
    Ok(ReadmeStatus {
        path: Some(name),
        drift: changed,
        changed: changed && (write || dry_run),
        dry_run,
        warnings,
    })
}

fn resolve_readme(fs: &dyn Fs, explicit: Option<&Path>) -> Result<Option<std::path::PathBuf>> {
    if let Some(path) = explicit {
        if !fs.exists(path) {
            anyhow::bail!("{} does not exist", path.display());
        }
        if !is_markdown(path) {
            anyhow::bail!("{} is not a Markdown README", path.display());
        }
        return Ok(Some(path.to_path_buf()));
    }
    let Some(name) = find_readme(fs) else {
        return Ok(None);
    };
    let path = Path::new(name);
    if !is_markdown(path) {
        return Ok(None);
    }
    Ok(Some(path.to_path_buf()))
}

fn is_markdown(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("md" | "markdown")
    )
}

fn linked_file(fs: &dyn Fs, ids: &[String], single: bool) -> Option<String> {
    if !single || ids.len() != 1 {
        return None;
    }
    if let Some(root) = root_filename(fs) {
        return Some(root);
    }
    let licenses = format!("LICENSES/{}.txt", ids[0]);
    fs.exists(Path::new(&licenses)).then_some(licenses)
}

fn root_filename(fs: &dyn Fs) -> Option<String> {
    crate::licence_name::LicenceName::primary_variants()
        .into_iter()
        .find(|path| fs.exists(path))
        .and_then(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(str::to_string)
        })
}

fn managed_block(fs: &dyn Fs, ids: &[String], single: bool) -> Option<String> {
    if ids.is_empty() {
        return None;
    }
    if single && ids.len() == 1 {
        let id = &ids[0];
        if let Some(file) = linked_file(fs, ids, true) {
            return Some(format!(
                "{MANAGED_START}\n{}\n\n{}{MANAGED_END}\n",
                badge_markdown(id, &file),
                license_section(id, &file)
            ));
        }
        return Some(format!(
            "{MANAGED_START}\n## License\n\nThis project is licensed under the {id} licence.\n{MANAGED_END}\n"
        ));
    }
    let present: Vec<&String> = ids
        .iter()
        .filter(|id| fs.exists(Path::new(&format!("LICENSES/{id}.txt"))))
        .collect();
    let directory = fs.exists(Path::new("LICENSES"));
    if present.is_empty() && !directory {
        return Some(format!(
            "{MANAGED_START}\n## License\n\nThis project uses more than one licence.\n{MANAGED_END}\n"
        ));
    }
    let mut body =
        format!("{MANAGED_START}\n## License\n\nThis project uses more than one licence.");
    if directory {
        body.push_str(" See [LICENSES/](LICENSES/).");
    }
    body.push_str("\n\n");
    for id in present {
        body.push_str(&format!("- [{id}](LICENSES/{id}.txt)\n"));
    }
    body.push_str(MANAGED_END);
    body.push('\n');
    Some(body)
}

fn merge_block(content: &str, block: Option<&str>) -> String {
    if let Some((start, end)) = managed_bounds(content) {
        let mut next = String::new();
        next.push_str(&content[..start]);
        if let Some(block) = block {
            next.push_str(block);
        }
        next.push_str(&content[end..]);
        return next;
    }
    let Some(block) = block else {
        return content.to_string();
    };
    if managed_badge().is_match(content) || managed_section().is_match(content) {
        let stripped = strip_legacy(content);
        if licence_heading().is_match(&without_fences(&stripped)) {
            return stripped;
        }
        return append_block(&stripped, block);
    }
    if licence_heading().is_match(&without_fences(content)) {
        return content.to_string();
    }
    append_block(content, block)
}

fn managed_bounds(content: &str) -> Option<(usize, usize)> {
    let start = content.find(MANAGED_START)?;
    let end = content[start..].find(MANAGED_END)? + start + MANAGED_END.len();
    let end = if content[end..].starts_with('\n') {
        end + 1
    } else {
        end
    };
    Some((start, end))
}

fn strip_legacy(content: &str) -> String {
    let without_badge = managed_badge().replace_all(content, "");
    managed_section()
        .replace_all(&without_badge, "")
        .into_owned()
}

fn append_block(body: &str, block: &str) -> String {
    if body.trim().is_empty() {
        return block.to_string();
    }
    let mut next = body.trim_end().to_string();
    next.push_str("\n\n");
    next.push_str(block);
    if !next.ends_with('\n') {
        next.push('\n');
    }
    next
}

fn fenced_block() -> &'static Regex {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)```.*?```|~~~.*?~~~").expect("code fence"));
    &RE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::MemFs;

    #[test]
    fn readme_override_enables_and_disables_config() {
        assert!(!readme_updates_enabled(None, None));
        assert!(readme_updates_enabled(None, Some(true)));
        assert!(!readme_updates_enabled(None, Some(false)));
        assert!(readme_updates_enabled(Some(true), Some(false)));
        assert!(!readme_updates_enabled(Some(false), Some(true)));
    }

    #[test]
    fn find_readme_returns_none_on_empty_fs() {
        let fs = MemFs::new();
        assert!(find_readme(&fs).is_none());
    }

    #[test]
    fn find_readme_finds_readme_md() {
        let fs = MemFs::new();
        fs.write(Path::new("README.md"), "# Hello").unwrap();
        assert_eq!(find_readme(&fs), Some("README.md"));
    }

    #[test]
    fn find_readme_prefers_md_over_txt() {
        let fs = MemFs::new();
        fs.write(Path::new("README.md"), "# Hello").unwrap();
        fs.write(Path::new("README.txt"), "Hello").unwrap();
        assert_eq!(find_readme(&fs), Some("README.md"));
    }

    #[test]
    fn badge_and_section_link_to_the_given_filename() {
        let badge = badge_markdown("Apache-2.0", "LICENSE.html");
        let section = license_section("Apache-2.0", "LICENSE.html");
        assert!(badge.contains("Apache-2.0"));
        assert!(badge.contains("shields.io"));
        assert!(badge.contains("](LICENSE.html)"));
        assert!(!badge.contains("LICENCE.txt"));
        assert!(section.contains("[Apache-2.0](LICENSE.html)"));
    }
}
