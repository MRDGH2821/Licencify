use anyhow::{Context, Result};
use ignore::gitignore::GitignoreBuilder;
use std::path::{Path, PathBuf};

use crate::cli::AnnotateStyle;
use crate::commands::generate::confirm_proceed;
use crate::fs::global_fs;
use crate::runtime::usage;
use crate::template::{self, render_with_context};

pub(crate) struct Request {
    pub paths: Vec<PathBuf>,
    pub licence: Vec<String>,
    pub author: Option<String>,
    pub year: Option<String>,
    pub style: AnnotateStyle,
    pub yes: bool,
}

enum Comment {
    Line(&'static str),
    Wrap(&'static str, &'static str),
}

struct Change {
    rel: String,
    contents: String,
    summary: String,
}

pub(crate) fn annotate(request: Request) -> Result<()> {
    let expression = one_expression(&request.licence)?;
    let author = request
        .author
        .as_deref()
        .map(str::trim)
        .filter(|author| !author.is_empty())
        .ok_or_else(|| usage("Pass --author or --copyright."))?
        .to_string();
    let year = request
        .year
        .filter(|year| !year.trim().is_empty())
        .unwrap_or_else(template::default_year);
    let copyright = format!("{year} {author}");
    let root = crate::config::Config::project_root()?.canonicalize()?;
    let cwd = std::env::current_dir()
        .context("could not determine the current directory")?
        .canonicalize()
        .context("could not resolve the current directory")?;
    let selected = selection(&root, &cwd, &request.paths)?;
    let files = covered_files(&root)?;
    let matcher = ignore_matcher(&root, &files)?;
    let mut changes = Vec::new();
    let mut errors = Vec::new();
    for (rel, path) in &files {
        if let Some(selected) = &selected
            && !in_selection(rel, selected)
        {
            continue;
        }
        if ignored(&matcher, path) {
            continue;
        }
        match plan_file(rel, path, request.style, &copyright, &expression) {
            Ok(Some(change)) => changes.push(change),
            Ok(None) => {}
            Err(message) => errors.push(format!("{rel}: {message}")),
        }
    }
    for id in expression_ids(&expression) {
        let rel = format!("LICENSES/{id}.txt");
        let path = root.join(&rel);
        if path.is_file() {
            continue;
        }
        match licence_text(&id, &year, &author) {
            Ok(contents) => changes.push(Change {
                rel,
                contents,
                summary: "create licence text".to_string(),
            }),
            Err(message) => errors.push(format!("LICENSES/{id}.txt: {message}")),
        }
    }
    if !errors.is_empty() {
        for error in &errors {
            eprintln!("{error}");
        }
        anyhow::bail!("annotate could not plan every selected file");
    }
    if changes.is_empty() {
        println!("No changes.");
        return Ok(());
    }
    print_plan(&changes);
    let proceed = confirm_proceed(request.yes, "Apply these annotations? [y/N] ", false)?;
    if !proceed {
        println!("Aborted.");
        return Ok(());
    }
    for change in &changes {
        write_project_file(&root, &change.rel, &change.contents)?;
    }
    Ok(())
}

fn one_expression(licences: &[String]) -> Result<String> {
    if licences.len() > 1 {
        return Err(usage(
            "Pass one SPDX expression. Licencify does not infer AND or OR from a list of licences.",
        ));
    }
    let raw = licences
        .first()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| usage("Pass --licence with an SPDX expression"))?;
    if raw.eq_ignore_ascii_case("UNLICENSED") {
        return Err(usage("UNLICENSED is not a valid licence"));
    }
    if raw.eq_ignore_ascii_case("proprietary") {
        return Ok("LicenseRef-Proprietary".to_string());
    }
    Ok(raw.to_string())
}

fn expression_ids(expression: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for token in expression.split_whitespace() {
        let token = token.trim_matches(|ch| ch == '(' || ch == ')');
        if token.is_empty() || matches!(token, "AND" | "OR" | "WITH") {
            continue;
        }
        if !ids.iter().any(|id: &String| id == token) {
            ids.push(token.to_string());
        }
    }
    ids
}

fn selection(root: &Path, cwd: &Path, paths: &[PathBuf]) -> Result<Option<Vec<String>>> {
    if paths.is_empty() {
        return Ok(None);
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
    Ok(Some(selected))
}

fn in_selection(rel: &str, selected: &[String]) -> bool {
    selected.iter().any(|path| {
        path.is_empty()
            || rel == path
            || rel.starts_with(&format!("{path}/"))
            || path.starts_with(&format!("{rel}/"))
    })
}

fn covered_files(root: &Path) -> Result<Vec<(String, PathBuf)>> {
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
        if rel.is_empty() || !is_covered(&rel) {
            continue;
        }
        files.push((rel, entry.path().to_path_buf()));
    }
    files.sort();
    Ok(files)
}

fn is_covered(rel: &str) -> bool {
    if rel == "LICENSES" || rel.starts_with("LICENSES/") {
        return false;
    }
    !rel.ends_with(".license")
}

fn ignore_matcher(
    root: &Path,
    files: &[(String, PathBuf)],
) -> Result<ignore::gitignore::Gitignore> {
    let mut builder = GitignoreBuilder::new(root);
    for (rel, path) in files {
        if (rel == ".gitignore" || rel.ends_with("/.gitignore"))
            && let Some(err) = builder.add(path)
        {
            anyhow::bail!("could not read {rel}: {err}");
        }
    }
    builder.build().context("could not read Git ignore rules")
}

fn ignored(matcher: &ignore::gitignore::Gitignore, path: &Path) -> bool {
    matches!(
        matcher.matched_path_or_any_parents(path, false),
        ignore::Match::Ignore(_)
    )
}

fn plan_file(
    rel: &str,
    path: &Path,
    style: AnnotateStyle,
    copyright: &str,
    licence: &str,
) -> std::result::Result<Option<Change>, String> {
    let bytes = std::fs::read(path).map_err(|_| "unreadable file".to_string())?;
    let binary = bytes.contains(&0);
    let text = if binary {
        String::new()
    } else {
        String::from_utf8(bytes).map_err(|_| "file is not UTF-8".to_string())?
    };
    let use_header = match style {
        AnnotateStyle::Header => true,
        AnnotateStyle::LicenseFile => false,
        AnnotateStyle::Auto => !binary && comment_style(rel).is_some(),
    };
    if use_header {
        let comment = comment_style(rel)
            .ok_or_else(|| format!("no comment header for `{rel}`; use --style license-file"))?;
        if binary {
            return Err("binary file has no comment header".to_string());
        }
        return plan_header_text(rel, &text, comment, copyright, licence);
    }
    plan_sidecar(rel, path, copyright, licence)
}

fn plan_header_text(
    rel: &str,
    text: &str,
    comment: Comment,
    copyright: &str,
    licence: &str,
) -> std::result::Result<Option<Change>, String> {
    let (copyrights, licences) = notices(text);
    if copyrights.is_empty() && licences.is_empty() {
        let header = render_header(comment, copyright, licence);
        return Ok(Some(Change {
            rel: rel.to_string(),
            contents: prepend_header(text, &header),
            summary: "add header".to_string(),
        }));
    }
    if copyrights == [copyright.to_string()] && licences == [licence.to_string()] {
        return Ok(None);
    }
    Err("existing SPDX metadata conflicts; use --augment or --replace".to_string())
}

fn plan_sidecar(
    rel: &str,
    path: &Path,
    copyright: &str,
    licence: &str,
) -> std::result::Result<Option<Change>, String> {
    let sidecar_rel = format!("{rel}.license");
    let sidecar = sidecar_path(path);
    let text = if sidecar.is_file() {
        std::fs::read_to_string(&sidecar).map_err(|_| format!("unreadable file {sidecar_rel}"))?
    } else {
        String::new()
    };
    let (copyrights, licences) = notices(&text);
    if copyrights.is_empty() && licences.is_empty() {
        return Ok(Some(Change {
            rel: sidecar_rel,
            contents: format!(
                "SPDX-FileCopyrightText: {copyright}\nSPDX-License-Identifier: {licence}\n"
            ),
            summary: "add .license file".to_string(),
        }));
    }
    if copyrights == [copyright.to_string()] && licences == [licence.to_string()] {
        return Ok(None);
    }
    Err(format!(
        "existing SPDX metadata in {sidecar_rel} conflicts; use --augment or --replace"
    ))
}

fn sidecar_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!("{name}.license"))
}

fn comment_style(rel: &str) -> Option<Comment> {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext)
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "rs" | "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "hh" | "js" | "mjs" | "cjs" | "ts"
        | "tsx" | "jsx" | "go" | "java" | "kt" | "kts" | "swift" | "css" | "scss" | "php"
        | "cs" | "scala" | "groovy" | "dart" => Some(Comment::Line("//")),
        "py" | "pyi" | "sh" | "bash" | "zsh" | "rb" | "pl" | "toml" | "yaml" | "yml" | "r"
        | "cmake" | "ps1" | "ini" | "cfg" | "conf" => Some(Comment::Line("#")),
        "sql" | "lua" | "hs" => Some(Comment::Line("--")),
        "html" | "xml" | "svg" | "md" | "markdown" | "xhtml" => {
            Some(Comment::Wrap("<!-- ", " -->"))
        }
        _ => match name {
            "Makefile" | "Dockerfile" | "Containerfile" => Some(Comment::Line("#")),
            _ => None,
        },
    }
}

fn render_header(comment: Comment, copyright: &str, licence: &str) -> Vec<String> {
    vec![
        format_line(&comment, &format!("SPDX-FileCopyrightText: {copyright}")),
        format_line(&comment, &format!("SPDX-License-Identifier: {licence}")),
    ]
}

fn format_line(comment: &Comment, body: &str) -> String {
    match comment {
        Comment::Line(prefix) => format!("{prefix} {body}"),
        Comment::Wrap(open, close) => format!("{open}{body}{close}"),
    }
}

fn prepend_header(text: &str, header: &[String]) -> String {
    let (shebang, rest) = split_shebang(text);
    let mut out = String::new();
    out.push_str(shebang);
    for line in header {
        out.push_str(line);
        out.push('\n');
    }
    if !rest.is_empty() && !rest.starts_with('\n') {
        out.push('\n');
    }
    out.push_str(rest);
    out
}

fn split_shebang(text: &str) -> (&str, &str) {
    if !text.starts_with("#!") {
        return ("", text);
    }
    match text.find('\n') {
        Some(index) => text.split_at(index + 1),
        None => (text, ""),
    }
}

fn notices(text: &str) -> (Vec<String>, Vec<String>) {
    let mut copyrights = Vec::new();
    let mut licences = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.contains("SPDX-SnippetBegin") {
            inside = true;
            continue;
        }
        if line.contains("SPDX-SnippetEnd") {
            inside = false;
            continue;
        }
        if inside {
            continue;
        }
        if let Some(value) = tag_value(line, "SPDX-FileCopyrightText") {
            if !value.is_empty() {
                copyrights.push(value);
            }
        } else if let Some(value) = tag_value(line, "SPDX-License-Identifier")
            && !value.is_empty()
        {
            licences.push(value);
        }
    }
    (copyrights, licences)
}

fn tag_value(line: &str, tag: &str) -> Option<String> {
    let index = line.find(tag)?;
    let rest = line[index + tag.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim();
    let rest = rest.strip_suffix("*/").unwrap_or(rest).trim();
    let rest = rest.strip_suffix("-->").unwrap_or(rest).trim();
    Some(rest.to_string())
}

fn licence_text(id: &str, year: &str, author: &str) -> std::result::Result<String, String> {
    let template = crate::licences::get(&id.to_ascii_lowercase())
        .map(|set| set.txt)
        .ok_or_else(|| format!("no bundled licence text for {id}"))?;
    render_with_context(
        template,
        &template::render_context(year, author, Some(author), None),
    )
    .map_err(|error| error.to_string())
}

fn print_plan(changes: &[Change]) {
    for change in changes {
        println!("{}: {}", change.rel, change.summary);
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
