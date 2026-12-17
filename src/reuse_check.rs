use anyhow::{Context, Result};
use ignore::gitignore::GitignoreBuilder;
use regex::Regex;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::nested_config::SHARED_RELATIVE;
use crate::runtime::{compliance, usage};
use crate::spdx::{SpdxExceptionIndex, SpdxIndex};

const REUSE_VERSION: &str = "3.3";
const COPYRIGHT_TAG: &str = "SPDX-FileCopyrightText";
const LICENCE_TAG: &str = "SPDX-License-Identifier";
const SNIPPET_BEGIN: &str = "SPDX-SnippetBegin";
const SNIPPET_END: &str = "SPDX-SnippetEnd";

pub(crate) fn report(
    output: Option<&Path>,
    creator_person: Option<&str>,
    creator_organization: Option<&str>,
) -> Result<()> {
    reject_multiline("creator person", creator_person)?;
    reject_multiline("creator organization", creator_organization)?;
    let survey = survey(&[])?;
    if survey
        .findings
        .iter()
        .any(|item| item.kind == "unreadable-ignore" || item.kind == "invalid-ignore")
    {
        println!("{}", survey.human());
        return Err(compliance());
    }
    let document = spdx_document(&survey, creator_person, creator_organization);
    if let Some(path) = output {
        crate::fs::global_fs()
            .write(path, &document)
            .with_context(|| format!("could not write {}", path.display()))?;
    } else {
        print!("{document}");
    }
    Ok(())
}

fn reject_multiline(label: &str, value: Option<&str>) -> Result<()> {
    if value.is_some_and(|text| text.contains('\n') || text.contains('\r')) {
        return Err(usage(format!("{label} must be a single line")));
    }
    Ok(())
}

fn spdx_document(
    survey: &Survey,
    creator_person: Option<&str>,
    creator_organization: Option<&str>,
) -> String {
    let created = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    let token = namespace_token(&survey.root_name);
    let namespace = format!(
        "https://spdx.org/documents/{token}-{}",
        chrono::Utc::now().timestamp_millis()
    );
    let mut lines = vec![
        "SPDXVersion: SPDX-2.3".to_string(),
        "DataLicense: CC0-1.0".to_string(),
        "SPDXID: SPDXRef-DOCUMENT".to_string(),
        format!("DocumentName: {}", one_line(&survey.root_name)),
        format!("DocumentNamespace: {namespace}"),
        format!("Creator: Tool: licencify {}", env!("CARGO_PKG_VERSION")),
    ];
    if let Some(person) = creator_person {
        lines.push(format!("Creator: Person: {}", one_line(person)));
    }
    if let Some(organization) = creator_organization {
        lines.push(format!("Creator: Organization: {}", one_line(organization)));
    }
    lines.push(format!("Created: {created}"));
    for index in 0..survey.files.len() {
        lines.push(format!(
            "Relationship: SPDXRef-DOCUMENT DESCRIBES SPDXRef-File-{index}"
        ));
    }
    let mut snippet_index = 0;
    for (index, file) in survey.files.iter().enumerate() {
        lines.push(format!("FileName: ./{}", file.rel));
        lines.push(format!("SPDXID: SPDXRef-File-{index}"));
        push_texts(&mut lines, "FileCopyrightText", &file.copyrights);
        push_texts(&mut lines, "LicenseInfoInFile", &file.licences);
        for snippet in &file.snippets {
            lines.push(format!("SnippetSPDXID: SPDXRef-Snippet-{snippet_index}"));
            lines.push(format!("SnippetFromFileSPDXID: SPDXRef-File-{index}"));
            lines.push(format!(
                "SnippetByteRange: {}:{}",
                snippet.byte_start, snippet.byte_end
            ));
            lines.push(format!(
                "SnippetLineRange: {}:{}",
                snippet.line_start, snippet.line_end
            ));
            push_texts(&mut lines, "SnippetCopyrightText", &snippet.copyrights);
            push_texts(&mut lines, "LicenseInfoInSnippet", &snippet.licences);
            snippet_index += 1;
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

fn push_texts(lines: &mut Vec<String>, tag: &str, values: &[String]) {
    if values.is_empty() {
        lines.push(format!("{tag}: NONE"));
        return;
    }
    for value in values {
        lines.push(format!("{tag}: {}", one_line(value)));
    }
}

fn one_line(value: &str) -> String {
    value.replace(['\n', '\r'], " ")
}

fn namespace_token(name: &str) -> String {
    let token: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' {
                ch
            } else {
                '-'
            }
        })
        .collect();
    if token.is_empty() {
        "project".to_string()
    } else {
        token
    }
}

pub(crate) fn check(paths: &[PathBuf]) -> Result<()> {
    let root = crate::config::Config::project_root()?;
    crate::nested_config::reject_legacy_tree(&root)?;
    let survey = survey(paths)?;
    if crate::config::invocation().json {
        println!("{}", serde_json::to_string(&survey.json())?);
    } else {
        println!("{}", survey.human());
    }
    if survey.findings.is_empty() {
        Ok(())
    } else {
        Err(compliance())
    }
}

struct Survey {
    whole: bool,
    selected: Vec<String>,
    findings: Vec<Finding>,
    skipped: Vec<Skipped>,
    files: Vec<Described>,
    root_name: String,
}

struct Finding {
    path: String,
    kind: &'static str,
    message: String,
}

struct Skipped {
    path: String,
    reason: String,
}

struct Described {
    rel: String,
    copyrights: Vec<String>,
    licences: Vec<String>,
    snippets: Vec<Snippet>,
}

struct Snippet {
    line_start: usize,
    line_end: usize,
    byte_start: usize,
    byte_end: usize,
    copyrights: Vec<String>,
    licences: Vec<String>,
}

impl Survey {
    fn human(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("REUSE version: {REUSE_VERSION}"));
        if self.whole {
            lines.push("Scope: whole project".to_string());
        } else {
            lines.push(format!(
                "Scope: selected paths ({})",
                self.selected.join(", ")
            ));
        }
        for finding in &self.findings {
            lines.push(format!("{}: {}", finding.path, finding.message));
        }
        for skipped in &self.skipped {
            lines.push(format!("skipped {}: {}", skipped.path, skipped.reason));
        }
        let subject = if self.whole {
            "The project is"
        } else {
            "Selected paths are"
        };
        let verdict = if self.findings.is_empty() {
            "compliant"
        } else {
            "not compliant"
        };
        lines.push(format!(
            "{subject} {verdict} with version {REUSE_VERSION} of the REUSE Specification."
        ));
        lines.join("\n")
    }

    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "reuse_version": REUSE_VERSION,
            "scope": if self.whole { "whole-project" } else { "paths" },
            "selected": self.selected,
            "compliant": self.findings.is_empty(),
            "findings": self.findings.iter().map(|finding| serde_json::json!({
                "path": finding.path,
                "kind": finding.kind,
                "message": finding.message,
            })).collect::<Vec<_>>(),
            "skipped": self.skipped.iter().map(|skipped| serde_json::json!({
                "path": skipped.path,
                "reason": skipped.reason,
            })).collect::<Vec<_>>(),
        })
    }
}

fn survey(paths: &[PathBuf]) -> Result<Survey> {
    let root = crate::config::Config::project_root()?.canonicalize()?;
    let cwd = std::env::current_dir()
        .context("could not determine current directory")?
        .canonicalize()
        .context("could not resolve current directory")?;
    let listed = list_files(&root)?;
    let selected = resolve_selection(&root, &cwd, paths)?;
    let git = root.join(".git").exists();
    let gitignore_paths = if git {
        gitignore_files(&root, &listed)
    } else {
        Vec::new()
    };
    if let Some(findings) = unreadable_ignores(&gitignore_paths) {
        return Ok(blocked(root, selected, findings));
    }
    let (git_matcher, git_findings) = build_git_matcher(&root, &gitignore_paths)?;
    if let Some(findings) = git_findings {
        return Ok(blocked(root, selected, findings));
    }
    let (vcs_matcher, vcs_findings) = build_vcs_matcher(&root, &listed)?;
    if let Some(findings) = vcs_findings {
        return Ok(blocked(root, selected, findings));
    }
    let pattern_lines = ignore_pattern_lines(&listed);
    let pattern_matcher = match build_pattern_matcher(&root, &pattern_lines) {
        Ok(matcher) => matcher,
        Err(findings) => return Ok(blocked(root, selected, findings)),
    };
    let (whole, selected_paths) = selected;
    let skipped = record_skips(
        &root,
        &git_matcher,
        &vcs_matcher,
        &pattern_matcher,
        whole,
        &selected_paths,
    );
    let configs = load_configs(&listed);
    let mut findings = configs.findings;
    let covered = covered_files(
        &root,
        &listed,
        &git_matcher,
        &vcs_matcher,
        &pattern_matcher,
        whole,
        &selected_paths,
        &configs.dep5,
        &configs.reuse,
        &mut findings,
    );
    if whole {
        let used = used_ids(&covered);
        for (rel, id) in licence_file_ids(&listed) {
            if !used.contains(&id) {
                findings.push(finding(
                    rel,
                    "unused-licence",
                    format!("unused licence file LICENSES/{id}.txt"),
                ));
            }
        }
    }
    for decl in configs
        .licencify
        .iter()
        .filter(|decl| decl_in_scope(decl, whole, &selected_paths, &covered))
    {
        let synced = configs
            .reuse
            .iter()
            .any(|other| same_declaration(decl, other));
        if !synced {
            findings.push(finding(
                decl.source_rel.clone(),
                "unsynchronised",
                format!(
                    "unsynchronised REUSE declaration for `{}`; synchronisation is needed",
                    decl.paths.join(", ")
                ),
            ));
        }
    }
    sort_findings(&mut findings);
    let root_name = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".to_string());
    Ok(Survey {
        whole,
        selected: selected_paths,
        findings,
        skipped,
        files: covered
            .into_iter()
            .map(|file| Described {
                rel: file.rel,
                copyrights: file.copyrights,
                licences: file.licences,
                snippets: file.snippets,
            })
            .collect(),
        root_name,
    })
}

fn blocked(root: PathBuf, selected: (bool, Vec<String>), findings: Vec<Finding>) -> Survey {
    let mut findings = findings;
    sort_findings(&mut findings);
    let root_name = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".to_string());
    Survey {
        whole: selected.0,
        selected: selected.1,
        findings,
        skipped: Vec::new(),
        files: Vec::new(),
        root_name,
    }
}

fn finding(path: impl Into<String>, kind: &'static str, message: impl Into<String>) -> Finding {
    Finding {
        path: path.into(),
        kind,
        message: message.into(),
    }
}

fn sort_findings(findings: &mut [Finding]) {
    findings.sort_by(|left, right| {
        (&left.path, left.kind, &left.message).cmp(&(&right.path, right.kind, &right.message))
    });
}

fn list_files(root: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut builder = ignore::WalkBuilder::new(root);
    builder
        .standard_filters(false)
        .hidden(false)
        .parents(false)
        .follow_links(false)
        .filter_entry(|entry| {
            !matches!(
                entry.file_name().to_str(),
                Some(".git" | ".hg" | ".jj" | ".pijul" | ".fossil-settings")
            )
        });
    let mut files = Vec::new();
    for entry in builder.build() {
        let entry = entry.context("could not list the project")?;
        let Some(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(root)
            .unwrap_or(entry.path())
            .to_string_lossy()
            .replace('\\', "/");
        if rel.is_empty() {
            continue;
        }
        files.push((rel, entry.path().to_path_buf()));
    }
    files.sort();
    Ok(files)
}

fn resolve_selection(root: &Path, cwd: &Path, paths: &[PathBuf]) -> Result<(bool, Vec<String>)> {
    if paths.is_empty() {
        return Ok((true, Vec::new()));
    }
    let mut selected = Vec::new();
    for path in paths {
        let absolute = if path.is_absolute() {
            path.clone()
        } else {
            cwd.join(path)
        };
        if !absolute.exists() {
            return Err(usage(format!("path not found: {}", path.display())));
        }
        let canon = absolute
            .canonicalize()
            .with_context(|| format!("could not resolve {}", path.display()))?;
        if !canon.starts_with(root) {
            return Err(usage(format!(
                "path is outside the project: {}",
                path.display()
            )));
        }
        let rel = canon
            .strip_prefix(root)
            .unwrap_or(canon.as_path())
            .to_string_lossy()
            .replace('\\', "/");
        selected.push(rel);
    }
    Ok((false, selected))
}

fn gitignore_files(root: &Path, listed: &[(String, PathBuf)]) -> Vec<(String, PathBuf)> {
    let mut paths: Vec<_> = listed
        .iter()
        .filter(|(rel, _)| rel == ".gitignore" || rel.ends_with("/.gitignore"))
        .cloned()
        .collect();
    let exclude = root.join(".git/info/exclude");
    if exclude.is_file() {
        paths.push((".git/info/exclude".to_string(), exclude));
    }
    paths
}

fn unreadable_ignores(paths: &[(String, PathBuf)]) -> Option<Vec<Finding>> {
    let mut findings = Vec::new();
    for (rel, path) in paths {
        if std::fs::read(path).is_err() {
            findings.push(finding(
                rel.clone(),
                "unreadable-ignore",
                "unreadable ignore rules",
            ));
        }
    }
    if findings.is_empty() {
        None
    } else {
        Some(findings)
    }
}

fn build_git_matcher(
    root: &Path,
    paths: &[(String, PathBuf)],
) -> Result<(ignore::gitignore::Gitignore, Option<Vec<Finding>>)> {
    let mut builder = GitignoreBuilder::new(root);
    let mut findings = Vec::new();
    for (rel, path) in paths {
        if let Some(err) = builder.add(path) {
            findings.push(finding(
                rel.clone(),
                "unreadable-ignore",
                format!("unreadable ignore rules: {err}"),
            ));
        }
    }
    if !findings.is_empty() {
        return Ok((
            builder.build().unwrap_or_else(|_| empty_ignore(root)),
            Some(findings),
        ));
    }
    let matcher = builder.build().context("could not read Git ignore rules")?;
    Ok((matcher, None))
}

#[derive(Default)]
struct VcsIgnores {
    matchers: Vec<VcsIgnoreMatcher>,
}

struct VcsIgnoreMatcher {
    kind: &'static str,
    glob: Vec<ignore::gitignore::Gitignore>,
    regex: Vec<(String, Regex)>,
}

fn build_vcs_matcher(
    root: &Path,
    listed: &[(String, PathBuf)],
) -> Result<(VcsIgnores, Option<Vec<Finding>>)> {
    let mut vcs = VcsIgnores::default();
    let mut findings = Vec::new();

    if root.join(".hg").is_dir()
        && let Some(path) = listed
            .iter()
            .find(|(rel, _)| rel == ".hgignore")
            .map(|(_, path)| path)
    {
        match build_mercurial_matcher(root, path, ".hgignore") {
            Ok(matcher) => vcs.matchers.push(matcher),
            Err(finding) => findings.push(finding),
        }
    }

    if root.join(".fossil-settings").is_dir() {
        let path = root.join(".fossil-settings/ignore-glob");
        if path.is_file() {
            match build_plain_vcs_matcher(root, &path, "Fossil", ".fossil-settings/ignore-glob") {
                Ok(matcher) => vcs.matchers.push(matcher),
                Err(finding) => findings.push(finding),
            }
        }
    }

    if root.join(".jj").is_dir() {
        for rel in [".jjignore", ".ignore", ".gitignore"] {
            if let Some(path) = listed
                .iter()
                .find(|(listed_rel, _)| listed_rel == rel)
                .map(|(_, path)| path)
            {
                match build_plain_vcs_matcher(root, path, "Jujutsu", rel) {
                    Ok(matcher) => vcs.matchers.push(matcher),
                    Err(finding) => findings.push(finding),
                }
            }
        }
    }

    if root.join(".pijul").is_dir() || root.join(".pijul").is_file() {
        for rel in [".ignore", ".pijulignore"] {
            if let Some(path) = listed
                .iter()
                .find(|(listed_rel, _)| listed_rel == rel)
                .map(|(_, path)| path)
            {
                match build_plain_vcs_matcher(root, path, "Pijul", rel) {
                    Ok(matcher) => vcs.matchers.push(matcher),
                    Err(finding) => findings.push(finding),
                }
            }
        }
    }

    if findings.is_empty() {
        Ok((vcs, None))
    } else {
        Ok((vcs, Some(findings)))
    }
}

fn read_ignore_text(path: &Path) -> std::result::Result<String, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("unreadable ignore rules: {err}"))?;
    if bytes.contains(&0) {
        return Err("malformed ignore rules: NUL byte".to_string());
    }
    String::from_utf8(bytes).map_err(|err| format!("malformed ignore rules: invalid UTF-8: {err}"))
}

fn build_plain_vcs_matcher(
    root: &Path,
    path: &Path,
    kind: &'static str,
    rel: &str,
) -> std::result::Result<VcsIgnoreMatcher, Finding> {
    let text = read_ignore_text(path).map_err(|message| {
        if message.starts_with("unreadable") {
            finding(rel, "unreadable-ignore", message)
        } else {
            finding(rel, "invalid-ignore", message)
        }
    })?;
    let mut builder = GitignoreBuilder::new(root);
    for line in text.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if let Err(err) = builder.add_line(Some(root.to_path_buf()), line) {
            return Err(finding(
                rel,
                "invalid-ignore",
                format!("malformed ignore rules: {err}"),
            ));
        }
    }
    let matcher = builder.build().map_err(|err| {
        finding(
            rel,
            "invalid-ignore",
            format!("malformed ignore rules: {err}"),
        )
    })?;
    Ok(VcsIgnoreMatcher {
        kind,
        glob: vec![matcher],
        regex: Vec::new(),
    })
}

fn build_mercurial_matcher(
    root: &Path,
    path: &Path,
    rel: &str,
) -> std::result::Result<VcsIgnoreMatcher, Finding> {
    let text = read_ignore_text(path).map_err(|message| {
        if message.starts_with("unreadable") {
            finding(rel, "unreadable-ignore", message)
        } else {
            finding(rel, "invalid-ignore", message)
        }
    })?;
    let mut syntax = "glob";
    let mut glob_lines = Vec::new();
    let mut regexes = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(value) = line.strip_prefix("syntax:") {
            syntax = value.trim();
            if !matches!(syntax, "glob" | "regexp" | "regex") {
                return Err(finding(
                    rel,
                    "invalid-ignore",
                    format!("malformed Mercurial ignore syntax: {syntax}"),
                ));
            }
            continue;
        }
        if let Some(pattern) = line.strip_prefix("glob:") {
            glob_lines.push(pattern);
            continue;
        }
        if let Some(pattern) = line
            .strip_prefix("regex:")
            .or_else(|| line.strip_prefix("regexp:"))
        {
            let compiled = Regex::new(pattern).map_err(|err| {
                finding(
                    rel,
                    "invalid-ignore",
                    format!("malformed Mercurial regex ignore rule: {err}"),
                )
            })?;
            regexes.push((pattern.to_string(), compiled));
            continue;
        }
        match syntax {
            "regexp" | "regex" => {
                let compiled = Regex::new(line).map_err(|err| {
                    finding(
                        rel,
                        "invalid-ignore",
                        format!("malformed Mercurial regex ignore rule: {err}"),
                    )
                })?;
                regexes.push((line.to_string(), compiled));
            }
            _ => glob_lines.push(line),
        }
    }

    let mut glob_matchers = Vec::new();
    if !glob_lines.is_empty() {
        let mut builder = GitignoreBuilder::new(root);
        for line in glob_lines {
            if let Err(err) = builder.add_line(Some(root.to_path_buf()), line) {
                return Err(finding(
                    rel,
                    "invalid-ignore",
                    format!("malformed Mercurial glob ignore rule: {err}"),
                ));
            }
        }
        let matcher = builder.build().map_err(|err| {
            finding(
                rel,
                "invalid-ignore",
                format!("malformed Mercurial ignore rules: {err}"),
            )
        })?;
        glob_matchers.push(matcher);
    }
    Ok(VcsIgnoreMatcher {
        kind: "Mercurial",
        glob: glob_matchers,
        regex: regexes,
    })
}

fn empty_ignore(root: &Path) -> ignore::gitignore::Gitignore {
    GitignoreBuilder::new(root)
        .build()
        .expect("empty ignore rules")
}

fn build_pattern_matcher(
    root: &Path,
    lines: &[String],
) -> std::result::Result<ignore::gitignore::Gitignore, Vec<Finding>> {
    let mut builder = GitignoreBuilder::new(root);
    let mut findings = Vec::new();
    for line in lines {
        if let Err(err) = builder.add_line(Some(root.to_path_buf()), line) {
            findings.push(finding(
                "ignore-patterns",
                "invalid-ignore",
                format!("invalid ignore pattern `{line}`: {err}"),
            ));
        }
    }
    if !findings.is_empty() {
        return Err(findings);
    }
    builder.build().map_err(|err| {
        vec![finding(
            "ignore-patterns",
            "invalid-ignore",
            format!("invalid ignore pattern: {err}"),
        )]
    })
}

fn ignore_pattern_lines(listed: &[(String, PathBuf)]) -> Vec<String> {
    let mut lines = Vec::new();
    for (rel, path) in listed {
        if !is_config_file(rel) && rel != "REUSE.toml" && !rel.ends_with("/REUSE.toml") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let Ok(value) = toml::from_str::<toml::Value>(&text) else {
            continue;
        };
        if let Some(patterns) = value
            .get("ignore-patterns")
            .and_then(|item| item.as_array())
        {
            for pattern in patterns {
                if let Some(pattern) = pattern.as_str()
                    && !pattern.trim().is_empty()
                {
                    lines.push(pattern.to_string());
                }
            }
        }
    }
    lines
}

fn is_config_file(rel: &str) -> bool {
    config_suffixes()
        .iter()
        .any(|suffix| rel == suffix || rel.ends_with(&format!("/{suffix}")))
}

fn config_suffixes() -> Vec<String> {
    let mut suffixes = Vec::new();
    for rel in SHARED_RELATIVE {
        suffixes.push((*rel).to_string());
        let path = Path::new(rel);
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(rel);
        let local = format!("{}.local.toml", name.trim_end_matches(".toml"));
        suffixes.push(
            path.with_file_name(local)
                .to_string_lossy()
                .replace('\\', "/"),
        );
    }
    suffixes
}

fn is_local_config(rel: &str) -> bool {
    rel.rsplit('/')
        .next()
        .is_some_and(|name| name.ends_with(".local.toml"))
}

struct Loaded {
    findings: Vec<Finding>,
    dep5: Vec<Declaration>,
    reuse: Vec<Declaration>,
    licencify: Vec<Declaration>,
}

struct Declaration {
    source_rel: String,
    dir_rel: String,
    depth: usize,
    order: usize,
    paths: Vec<String>,
    globs: Vec<Regex>,
    precedence: Precedence,
    copyrights: Vec<String>,
    copyright_set: bool,
    licences: Vec<String>,
    licence_set: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Precedence {
    Closest,
    Aggregate,
    Override,
}

fn load_configs(listed: &[(String, PathBuf)]) -> Loaded {
    let mut loaded = Loaded {
        findings: Vec::new(),
        dep5: Vec::new(),
        reuse: Vec::new(),
        licencify: Vec::new(),
    };
    for (rel, path) in listed {
        if rel == ".reuse/dep5" || rel.ends_with("/.reuse/dep5") {
            match std::fs::read_to_string(path) {
                Ok(text) => match parse_dep5(rel, &text) {
                    Ok(decls) => loaded.dep5.extend(decls),
                    Err(message) => {
                        loaded
                            .findings
                            .push(finding(rel.clone(), "malformed-config", message))
                    }
                },
                Err(_) => {
                    loaded
                        .findings
                        .push(finding(rel.clone(), "unreadable-file", "unreadable file"))
                }
            }
            continue;
        }
        if rel == "REUSE.toml" || rel.ends_with("/REUSE.toml") {
            push_toml_declarations(rel, path, false, &mut loaded.reuse, &mut loaded.findings);
            continue;
        }
        if is_config_file(rel) {
            push_toml_declarations(rel, path, true, &mut loaded.licencify, &mut loaded.findings);
        }
    }
    loaded.reuse.sort_by(|left, right| {
        left.depth
            .cmp(&right.depth)
            .then(left.source_rel.cmp(&right.source_rel))
            .then(left.order.cmp(&right.order))
    });
    loaded
}

fn push_toml_declarations(
    rel: &str,
    path: &Path,
    licencify: bool,
    into: &mut Vec<Declaration>,
    findings: &mut Vec<Finding>,
) {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => {
            findings.push(finding(rel, "unreadable-file", "unreadable file"));
            return;
        }
    };
    let value = match toml::from_str::<toml::Value>(&text) {
        Ok(value) => value,
        Err(_) => {
            let message = if licencify {
                "malformed licencify.toml"
            } else {
                "malformed REUSE.toml"
            };
            findings.push(finding(rel, "malformed-config", message));
            return;
        }
    };
    if licencify && is_local_config(rel) {
        if local_has_reuse_fields(&value) {
            findings.push(finding(
                rel,
                "malformed-config",
                "local config cannot contain REUSE declarations",
            ));
        }
        return;
    }
    match parse_annotations(rel, &value) {
        Ok(mut decls) => {
            if licencify {
                let covered = crate::nested_config::covered_directory(rel);
                let depth = if covered.is_empty() {
                    0
                } else {
                    covered.matches('/').count() + 1
                };
                for decl in &mut decls {
                    decl.dir_rel = covered.clone();
                    decl.depth = depth;
                }
            }
            into.extend(decls);
        }
        Err(message) => findings.push(finding(rel, "malformed-config", message)),
    }
}

fn local_has_reuse_fields(value: &toml::Value) -> bool {
    let Some(annotations) = value.get("annotations").and_then(|item| item.as_array()) else {
        return false;
    };
    annotations.iter().any(|item| {
        item.get("SPDX-FileCopyrightText").is_some()
            || item.get("SPDX-License-Identifier").is_some()
    })
}

fn parse_annotations(
    rel: &str,
    value: &toml::Value,
) -> std::result::Result<Vec<Declaration>, String> {
    let Some(annotations) = value.get("annotations") else {
        return Ok(Vec::new());
    };
    let Some(annotations) = annotations.as_array() else {
        return Err("annotations must be an array".to_string());
    };
    let mut declarations = Vec::new();
    for (order, item) in annotations.iter().enumerate() {
        let Some(table) = item.as_table() else {
            return Err(format!("annotation {order} is not a table"));
        };
        let paths = match table.get("path") {
            Some(toml::Value::String(path)) => vec![path.clone()],
            Some(toml::Value::Array(items)) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect(),
            _ => return Err(format!("annotation {order} is missing path")),
        };
        if paths.is_empty() {
            return Err(format!("annotation {order} is missing path"));
        }
        let precedence = match table.get("precedence").and_then(|item| item.as_str()) {
            None => Precedence::Closest,
            Some("closest") => Precedence::Closest,
            Some("aggregate") => Precedence::Aggregate,
            Some("override") => Precedence::Override,
            Some(other) => return Err(format!("invalid precedence `{other}`")),
        };
        let (copyrights, copyright_set) = string_list(table.get("SPDX-FileCopyrightText"))?;
        let (licences, licence_set) = string_list(table.get("SPDX-License-Identifier"))?;
        declarations.push(make_declaration(
            rel,
            order,
            paths,
            precedence,
            copyrights,
            copyright_set,
            licences,
            licence_set,
        )?);
    }
    Ok(declarations)
}

fn string_list(value: Option<&toml::Value>) -> std::result::Result<(Vec<String>, bool), String> {
    match value {
        None => Ok((Vec::new(), false)),
        Some(toml::Value::String(text)) => Ok((vec![text.clone()], true)),
        Some(toml::Value::Array(items)) => {
            let mut texts = Vec::new();
            for item in items {
                let Some(text) = item.as_str() else {
                    return Err("SPDX annotation values must be strings".to_string());
                };
                texts.push(text.to_string());
            }
            Ok((texts, true))
        }
        Some(_) => Err("SPDX annotation values must be strings".to_string()),
    }
}

#[allow(clippy::too_many_arguments)]
fn make_declaration(
    rel: &str,
    order: usize,
    paths: Vec<String>,
    precedence: Precedence,
    copyrights: Vec<String>,
    copyright_set: bool,
    licences: Vec<String>,
    licence_set: bool,
) -> std::result::Result<Declaration, String> {
    let dir_rel = parent_rel(rel);
    let depth = if dir_rel.is_empty() {
        0
    } else {
        dir_rel.matches('/').count() + 1
    };
    let mut globs = Vec::new();
    for pattern in &paths {
        let regex = Regex::new(&glob_regex(pattern))
            .map_err(|_| format!("invalid path pattern `{pattern}`"))?;
        globs.push(regex);
    }
    Ok(Declaration {
        source_rel: rel.to_string(),
        dir_rel,
        depth,
        order,
        paths,
        globs,
        precedence,
        copyrights,
        copyright_set,
        licences,
        licence_set,
    })
}

fn parent_rel(rel: &str) -> String {
    match rel.rfind('/') {
        Some(index) => rel[..index].to_string(),
        None => String::new(),
    }
}

fn parse_dep5(rel: &str, text: &str) -> std::result::Result<Vec<Declaration>, String> {
    let mut paragraphs = Vec::new();
    let mut current = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                paragraphs.push(std::mem::take(&mut current));
            }
        } else {
            current.push(line.to_string());
        }
    }
    if !current.is_empty() {
        paragraphs.push(current);
    }
    let mut declarations = Vec::new();
    for (order, paragraph) in paragraphs.into_iter().enumerate() {
        let fields = dep5_fields(&paragraph);
        let Some(files) = fields.iter().find(|(name, _)| name == "Files") else {
            continue;
        };
        let paths: Vec<String> = files
            .1
            .split_whitespace()
            .map(str::to_string)
            .filter(|path| !path.is_empty())
            .collect();
        if paths.is_empty() {
            continue;
        }
        let copyrights = fields
            .iter()
            .find(|(name, _)| name == "Copyright")
            .map(|(_, value)| split_dep5_lines(value))
            .unwrap_or_default();
        let licences = fields
            .iter()
            .find(|(name, _)| name == "License")
            .map(|(_, value)| value.lines().next().unwrap_or("").trim().to_string())
            .filter(|value| !value.is_empty())
            .into_iter()
            .collect::<Vec<_>>();
        let mut declaration = make_declaration(
            rel,
            order,
            paths,
            Precedence::Closest,
            copyrights,
            fields.iter().any(|(name, _)| name == "Copyright"),
            licences,
            fields.iter().any(|(name, _)| name == "License"),
        )?;
        // `.reuse/dep5` covers the directory that contains `.reuse`, not `.reuse` itself.
        let covered_dir = parent_rel(&parent_rel(rel));
        declaration.depth = if covered_dir.is_empty() {
            0
        } else {
            covered_dir.matches('/').count() + 1
        };
        declaration.dir_rel = covered_dir;
        declarations.push(declaration);
    }
    Ok(declarations)
}

fn split_dep5_lines(value: &str) -> Vec<String> {
    value
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

fn dep5_fields(lines: &[String]) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':')
            && name.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
            && !name.is_empty()
            && !line.starts_with(char::is_whitespace)
        {
            fields.push((name.to_string(), value.trim().to_string()));
        } else if let Some((_, current)) = fields.last_mut() {
            current.push('\n');
            current.push_str(line.trim());
        }
    }
    fields
}

fn glob_regex(pattern: &str) -> String {
    let pattern = if pattern.contains('/') || pattern.contains("**") {
        pattern.to_string()
    } else {
        format!("**/{pattern}")
    };
    let chars: Vec<char> = pattern.chars().collect();
    let mut regex = String::from("^");
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '*' && chars.get(index + 1) == Some(&'*') {
            if chars.get(index + 2) == Some(&'/') {
                regex.push_str("(?:.*/)?");
                index += 3;
            } else {
                regex.push_str(".*");
                index += 2;
            }
            continue;
        }
        match chars[index] {
            '*' => regex.push_str("[^/]*"),
            '?' => regex.push_str("[^/]"),
            ch => {
                if ".+()|[]{}^$\\".contains(ch) {
                    regex.push('\\');
                }
                regex.push(ch);
            }
        }
        index += 1;
    }
    regex.push('$');
    regex
}

fn decl_matches(decl: &Declaration, file_rel: &str) -> bool {
    let Some(local) = path_under(&decl.dir_rel, file_rel) else {
        return false;
    };
    decl.globs.iter().any(|glob| glob.is_match(local))
}

fn path_under<'a>(dir: &str, file: &'a str) -> Option<&'a str> {
    if dir.is_empty() {
        return Some(file);
    }
    file.strip_prefix(dir)?.strip_prefix('/')
}

fn same_declaration(left: &Declaration, right: &Declaration) -> bool {
    left.dir_rel == right.dir_rel
        && left.precedence == right.precedence
        && set_of(&left.paths) == set_of(&right.paths)
        && set_of(&left.copyrights) == set_of(&right.copyrights)
        && set_of(&left.licences) == set_of(&right.licences)
}

fn set_of(values: &[String]) -> BTreeSet<&str> {
    values.iter().map(String::as_str).collect()
}

fn decl_in_scope(decl: &Declaration, whole: bool, selected: &[String], files: &[Covered]) -> bool {
    if !decl.copyright_set && !decl.licence_set {
        return false;
    }
    if whole {
        return true;
    }
    files.iter().any(|file| decl_matches(decl, &file.rel))
        || selected.iter().any(|path| decl_matches(decl, path))
}

struct Covered {
    rel: String,
    copyrights: Vec<String>,
    licences: Vec<String>,
    snippets: Vec<Snippet>,
    ids: BTreeSet<String>,
}

#[allow(clippy::too_many_arguments)]
fn covered_files(
    root: &Path,
    listed: &[(String, PathBuf)],
    git: &ignore::gitignore::Gitignore,
    vcs: &VcsIgnores,
    patterns: &ignore::gitignore::Gitignore,
    whole: bool,
    selected: &[String],
    dep5: &[Declaration],
    reuse: &[Declaration],
    findings: &mut Vec<Finding>,
) -> Vec<Covered> {
    let mut covered = Vec::new();
    for (rel, path) in listed {
        if !is_covered(rel) {
            continue;
        }
        if ignored(root, git, vcs, patterns, path, false) {
            continue;
        }
        if !whole && !selected_in_scope(selected, rel) {
            continue;
        }
        if let Some(file) = describe_file(root, rel, path, dep5, reuse, findings) {
            covered.push(file);
        }
    }
    covered
}

fn selected_in_scope(selected: &[String], rel: &str) -> bool {
    selected.iter().any(|path| {
        if path.is_empty() {
            return true;
        }
        rel == path || rel.starts_with(&format!("{path}/"))
    })
}

fn is_covered(rel: &str) -> bool {
    if rel == "LICENSES" || rel.starts_with("LICENSES/") {
        return false;
    }
    if matches!(
        rel,
        ".hgignore" | ".jjignore" | ".pijulignore" | ".ignore" | ".fossil-settings/ignore-glob"
    ) {
        return false;
    }
    !rel.ends_with(".license")
}

fn ignore_reason(
    root: &Path,
    git: &ignore::gitignore::Gitignore,
    vcs: &VcsIgnores,
    patterns: &ignore::gitignore::Gitignore,
    path: &Path,
    is_dir: bool,
) -> Option<String> {
    if matches!(
        git.matched_path_or_any_parents(path, is_dir),
        ignore::Match::Ignore(_)
    ) {
        return Some("ignored by Git".to_string());
    }
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    for matcher in &vcs.matchers {
        for glob in &matcher.glob {
            if matches!(
                glob.matched_path_or_any_parents(path, is_dir),
                ignore::Match::Ignore(_)
            ) {
                return Some(format!("ignored by {}", matcher.kind));
            }
        }
        for (_, regex) in &matcher.regex {
            if regex.is_match(&rel) {
                return Some(format!("ignored by {}", matcher.kind));
            }
        }
    }
    if matches!(
        patterns.matched_path_or_any_parents(path, is_dir),
        ignore::Match::Ignore(_)
    ) {
        return Some("ignored by ignore-patterns".to_string());
    }
    None
}

fn ignored(
    root: &Path,
    git: &ignore::gitignore::Gitignore,
    vcs: &VcsIgnores,
    patterns: &ignore::gitignore::Gitignore,
    path: &Path,
    is_dir: bool,
) -> bool {
    ignore_reason(root, git, vcs, patterns, path, is_dir).is_some()
}

fn describe_file(
    root: &Path,
    rel: &str,
    path: &Path,
    dep5: &[Declaration],
    reuse: &[Declaration],
    findings: &mut Vec<Finding>,
) -> Option<Covered> {
    let index = match SpdxIndex::load() {
        Ok(index) => index,
        Err(_) => {
            findings.push(finding(
                rel,
                "unreadable-file",
                "could not load SPDX licence data",
            ));
            return None;
        }
    };
    let exceptions = match SpdxExceptionIndex::load_embedded() {
        Ok(exceptions) => exceptions,
        Err(_) => {
            findings.push(finding(
                rel,
                "unreadable-file",
                "could not load SPDX licence data",
            ));
            return None;
        }
    };
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => {
            findings.push(finding(rel, "unreadable-file", "unreadable file"));
            return None;
        }
    };
    let binary = bytes.contains(&0);
    let text = if binary {
        String::new()
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let mut parsed = if binary {
        Parsed::default()
    } else {
        parse_spdx(&text)
    };
    let sidecar = sidecar_path(path);
    if sidecar.is_file() {
        match std::fs::read_to_string(&sidecar) {
            Ok(side_text) => {
                let side = parse_spdx(&side_text);
                parsed.copyrights = side.copyrights;
                parsed.licences = side.licences;
            }
            Err(_) => {
                let side_rel = format!("{rel}.license");
                findings.push(finding(side_rel, "unreadable-file", "unreadable file"));
            }
        }
    }
    if let Some(dep) = dep5.iter().rev().find(|decl| decl_matches(decl, rel)) {
        apply_closest(&mut parsed, dep);
    }
    for decl in reuse.iter().filter(|decl| decl_matches(decl, rel)) {
        apply_declaration(&mut parsed, decl);
    }
    if parsed.malformed {
        findings.push(finding(rel, "malformed-snippet", "malformed snippet block"));
    }
    if parsed.copyrights.is_empty() {
        findings.push(finding(rel, "missing-copyright", "missing copyright"));
    }
    if parsed.licences.is_empty() {
        findings.push(finding(rel, "missing-licence", "missing licence"));
    }
    let mut ids = BTreeSet::new();
    analyse_expressions(
        rel,
        &parsed.licences,
        &index,
        &exceptions,
        findings,
        &mut ids,
    );
    for snippet in &parsed.snippets {
        analyse_expressions(
            rel,
            &snippet.licences,
            &index,
            &exceptions,
            findings,
            &mut ids,
        );
    }
    for id in &ids {
        if !root.join("LICENSES").join(format!("{id}.txt")).is_file() {
            findings.push(finding(
                rel,
                "missing-licence-file",
                format!("missing licence file LICENSES/{id}.txt"),
            ));
        }
    }
    Some(Covered {
        rel: rel.to_string(),
        copyrights: parsed.copyrights,
        licences: parsed.licences,
        snippets: parsed.snippets,
        ids,
    })
}

fn sidecar_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!("{name}.license"))
}

fn apply_closest(parsed: &mut Parsed, decl: &Declaration) {
    if parsed.copyrights.is_empty() && decl.copyright_set {
        parsed.copyrights.clone_from(&decl.copyrights);
    }
    if parsed.licences.is_empty() && decl.licence_set {
        parsed.licences.clone_from(&decl.licences);
    }
}

fn apply_declaration(parsed: &mut Parsed, decl: &Declaration) {
    match decl.precedence {
        Precedence::Override => {
            if decl.copyright_set {
                parsed.copyrights.clone_from(&decl.copyrights);
            }
            if decl.licence_set {
                parsed.licences.clone_from(&decl.licences);
            }
        }
        Precedence::Aggregate => {
            extend_unique(&mut parsed.copyrights, &decl.copyrights);
            extend_unique(&mut parsed.licences, &decl.licences);
        }
        Precedence::Closest => apply_closest(parsed, decl),
    }
}

fn extend_unique(dest: &mut Vec<String>, extra: &[String]) {
    for item in extra {
        if !dest.iter().any(|have| have == item) {
            dest.push(item.clone());
        }
    }
}

fn analyse_expressions(
    rel: &str,
    expressions: &[String],
    index: &SpdxIndex,
    exceptions: &SpdxExceptionIndex,
    findings: &mut Vec<Finding>,
    ids: &mut BTreeSet<String>,
) {
    for expression in expressions {
        match resolve_expression(expression, index, exceptions) {
            Ok(items) => {
                for item in items {
                    match item {
                        Item::Licence { id, deprecated } => {
                            if deprecated {
                                findings.push(finding(
                                    rel,
                                    "deprecated-identifier",
                                    format!("deprecated SPDX identifier {id}"),
                                ));
                            }
                            ids.insert(id);
                        }
                        Item::Exception { id, deprecated } => {
                            if deprecated {
                                findings.push(finding(
                                    rel,
                                    "deprecated-identifier",
                                    format!("deprecated SPDX identifier {id}"),
                                ));
                            }
                            ids.insert(id);
                        }
                    }
                }
            }
            Err(()) => findings.push(finding(
                rel,
                "invalid-expression",
                format!("invalid SPDX expression `{expression}`"),
            )),
        }
    }
}

enum Item {
    Licence { id: String, deprecated: bool },
    Exception { id: String, deprecated: bool },
}

fn resolve_expression(
    expression: &str,
    index: &SpdxIndex,
    exceptions: &SpdxExceptionIndex,
) -> std::result::Result<Vec<Item>, ()> {
    let tokens = parse_expression(expression).ok_or(())?;
    let mut items = Vec::new();
    for token in tokens {
        items.push(resolve_token(token, index, exceptions)?);
    }
    Ok(items)
}

enum Token {
    Licence(String),
    Exception(String),
}

fn resolve_token(
    token: Token,
    index: &SpdxIndex,
    exceptions: &SpdxExceptionIndex,
) -> std::result::Result<Item, ()> {
    match token {
        Token::Licence(raw) => {
            if let Some(licence) = index.find(&raw) {
                return Ok(Item::Licence {
                    id: licence.license_id.clone(),
                    deprecated: licence.is_deprecated_license_id,
                });
            }
            if let Some(base) = raw.strip_suffix('+')
                && let Some(licence) = index.find(base)
            {
                return Ok(Item::Licence {
                    id: licence.license_id.clone(),
                    deprecated: licence.is_deprecated_license_id,
                });
            }
            if is_license_ref(&raw) {
                return Ok(Item::Licence {
                    id: raw,
                    deprecated: false,
                });
            }
            Err(())
        }
        Token::Exception(raw) => {
            let exception = exceptions.find(&raw).ok_or(())?;
            Ok(Item::Exception {
                id: exception.exception_id.clone(),
                deprecated: exception.is_deprecated,
            })
        }
    }
}

fn is_license_ref(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("LicenseRef-") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '.')
}

struct Parser<'a> {
    s: &'a str,
    i: usize,
}

fn parse_expression(expression: &str) -> Option<Vec<Token>> {
    let mut parser = Parser {
        s: expression,
        i: 0,
    };
    let tokens = parser.parse_or()?;
    parser.skip();
    if parser.i != parser.s.len() || tokens.is_empty() {
        return None;
    }
    Some(tokens)
}

impl<'a> Parser<'a> {
    fn skip(&mut self) {
        self.i += self.s[self.i..]
            .chars()
            .take_while(|ch| ch.is_whitespace())
            .map(char::len_utf8)
            .sum::<usize>();
    }

    fn eat(&mut self, token: &str) -> bool {
        self.skip();
        if self.s[self.i..].starts_with(token) {
            self.i += token.len();
            true
        } else {
            false
        }
    }

    fn eat_word(&mut self, word: &str) -> bool {
        self.skip();
        if !self.word_at(word) {
            return false;
        }
        self.i += word.len();
        true
    }

    fn word_at(&self, word: &str) -> bool {
        let rest = &self.s[self.i..];
        if !rest.starts_with(word) {
            return false;
        }
        match rest[word.len()..].chars().next() {
            None => true,
            Some(ch) => !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '.' || ch == '+'),
        }
    }

    fn read_id(&mut self) -> Option<String> {
        self.skip();
        let start = self.i;
        let mut len = 0;
        for ch in self.s[self.i..].chars() {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '.' {
                len += ch.len_utf8();
            } else {
                break;
            }
        }
        if len == 0 {
            return None;
        }
        self.i += len;
        if self.s[self.i..].starts_with('+') {
            self.i += 1;
        }
        Some(self.s[start..self.i].to_string())
    }

    fn parse_or(&mut self) -> Option<Vec<Token>> {
        let mut tokens = self.parse_and()?;
        while self.eat_word("OR") {
            tokens.extend(self.parse_and()?);
        }
        Some(tokens)
    }

    fn parse_and(&mut self) -> Option<Vec<Token>> {
        let mut tokens = self.parse_with()?;
        while self.eat_word("AND") {
            tokens.extend(self.parse_with()?);
        }
        Some(tokens)
    }

    fn parse_with(&mut self) -> Option<Vec<Token>> {
        let mut tokens = self.parse_primary()?;
        if self.eat_word("WITH") {
            let id = self.read_id()?;
            tokens.push(Token::Exception(id));
        }
        Some(tokens)
    }

    fn parse_primary(&mut self) -> Option<Vec<Token>> {
        self.skip();
        if self.eat("(") {
            let tokens = self.parse_or()?;
            if !self.eat(")") {
                return None;
            }
            return Some(tokens);
        }
        let id = self.read_id()?;
        Some(vec![Token::Licence(id)])
    }
}

#[derive(Default)]
struct Parsed {
    copyrights: Vec<String>,
    licences: Vec<String>,
    snippets: Vec<Snippet>,
    malformed: bool,
}

fn parse_spdx(text: &str) -> Parsed {
    let mut parsed = Parsed::default();
    let mut inside = false;
    let mut line_start = 0;
    let mut byte_start = 0;
    let mut snippet_copyrights = Vec::new();
    let mut snippet_licences = Vec::new();
    let mut offset = 0;
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let line_no = index + 1;
        let body = line.trim_end_matches(['\n', '\r']);
        if body.contains(SNIPPET_BEGIN) {
            if inside {
                parsed.malformed = true;
            }
            inside = true;
            line_start = line_no;
            byte_start = offset + 1;
            snippet_copyrights.clear();
            snippet_licences.clear();
        } else if body.contains(SNIPPET_END) {
            if !inside || snippet_licences.is_empty() {
                parsed.malformed = true;
            } else {
                parsed.snippets.push(Snippet {
                    line_start,
                    line_end: line_no,
                    byte_start,
                    byte_end: offset + line.len(),
                    copyrights: snippet_copyrights.clone(),
                    licences: snippet_licences.clone(),
                });
            }
            inside = false;
        } else if let Some(value) = tag_value(body, COPYRIGHT_TAG) {
            if inside {
                snippet_copyrights.push(value);
            } else if !value.is_empty() {
                parsed.copyrights.push(value);
            }
        } else if let Some(value) = tag_value(body, LICENCE_TAG) {
            if inside {
                if !value.is_empty() {
                    snippet_licences.push(value);
                }
            } else if !value.is_empty() {
                parsed.licences.push(value);
            }
        }
        offset += line.len();
    }
    if inside {
        parsed.malformed = true;
    }
    parsed
}

fn tag_value(line: &str, tag: &str) -> Option<String> {
    let index = line.find(tag)?;
    let rest = line[index + tag.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim();
    let rest = rest.strip_suffix("*/").unwrap_or(rest).trim();
    let rest = rest.strip_suffix("-->").unwrap_or(rest).trim();
    Some(rest.to_string())
}

fn used_ids(files: &[Covered]) -> BTreeSet<String> {
    files
        .iter()
        .flat_map(|file| file.ids.iter().cloned())
        .collect()
}

fn licence_file_ids(listed: &[(String, PathBuf)]) -> Vec<(String, String)> {
    listed
        .iter()
        .filter_map(|(rel, _)| {
            let name = rel.strip_prefix("LICENSES/")?;
            if name.contains('/') {
                return None;
            }
            let id = name.strip_suffix(".txt")?;
            Some((rel.clone(), id.to_string()))
        })
        .collect()
}

fn record_skips(
    root: &Path,
    git: &ignore::gitignore::Gitignore,
    vcs: &VcsIgnores,
    patterns: &ignore::gitignore::Gitignore,
    whole: bool,
    selected: &[String],
) -> Vec<Skipped> {
    if whole {
        return Vec::new();
    }
    let mut skipped = Vec::new();
    for rel in selected {
        let absolute = root.join(rel);
        let is_dir = absolute.is_dir();
        if let Some(reason) = ignore_reason(root, git, vcs, patterns, &absolute, is_dir) {
            skipped.push(Skipped {
                path: rel.clone(),
                reason,
            });
        } else if !is_dir && !is_covered(rel) {
            skipped.push(Skipped {
                path: rel.clone(),
                reason: "not a covered file".to_string(),
            });
        }
    }
    skipped
}
