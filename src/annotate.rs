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
    pub copyright: Option<String>,
    pub style: AnnotateStyle,
    pub override_reuse: bool,
    pub augment: bool,
    pub replace: bool,
    pub dry_run: bool,
    pub yes: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NoticeMode {
    Add,
    Augment,
    Replace,
}

enum Comment {
    Line(&'static str),
    Wrap(&'static str, &'static str),
    Bare,
}

struct Change {
    rel: String,
    contents: String,
    summary: String,
    remove: bool,
}

pub(crate) fn annotate(request: Request) -> Result<()> {
    let expression = one_expression(&request.licence)?;
    let explicit_copyright = request
        .copyright
        .as_deref()
        .map(str::trim)
        .filter(|copyright| !copyright.is_empty())
        .map(str::to_string);
    let supplied_author = request
        .author
        .as_deref()
        .map(str::trim)
        .filter(|author| !author.is_empty())
        .map(str::to_string);
    let (author, email, from_git) = if let Some(author) = supplied_author {
        (author, None, false)
    } else if let Some(copyright) = explicit_copyright.clone() {
        (copyright, None, false)
    } else if let Some((name, email)) = git_identity() {
        (name, email, true)
    } else {
        return Err(usage("Pass --author or --copyright."));
    };
    if from_git && !request.yes {
        return Err(usage(format!(
            "Git author {author} is not applied without acceptance. Re-run with --yes or pass --author."
        )));
    }
    let year = request
        .year
        .filter(|year| !year.trim().is_empty())
        .unwrap_or_else(template::default_year);
    let copyright = if let Some(copyright) = explicit_copyright.clone() {
        copyright
    } else if let Some(email) = email.as_deref() {
        format!("{year} {author} <{email}>")
    } else {
        format!("{year} {author}")
    };
    let explicit_copyright = explicit_copyright.is_some();
    let mode = if request.augment && request.replace {
        return Err(usage("Pass either --augment or --replace."));
    } else if request.replace {
        NoticeMode::Replace
    } else if request.augment {
        NoticeMode::Augment
    } else {
        NoticeMode::Add
    };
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
    let mut reuse_paths = Vec::new();
    for (rel, path) in &files {
        if let Some(selected) = &selected
            && !in_selection(rel, selected)
        {
            continue;
        }
        if ignored(&matcher, path) || is_dep5(rel) {
            continue;
        }
        match plan_file(
            rel,
            path,
            request.style,
            &copyright,
            &expression,
            explicit_copyright,
            mode,
        ) {
            Ok(FilePlan::Write(change)) => changes.push(change),
            Ok(FilePlan::Skip) => {}
            Ok(FilePlan::Reuse) => reuse_paths.push(rel.clone()),
            Err(message) => errors.push(format!("{rel}: {message}")),
        }
    }
    if !reuse_paths.is_empty() {
        match plan_reuse_toml(
            &root,
            &reuse_paths,
            &copyright,
            &expression,
            request.override_reuse,
            mode,
        ) {
            Ok(Some(change)) => changes.push(change),
            Ok(None) => {}
            Err(message) => errors.push(message),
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
                remove: false,
            }),
            Err(message) => errors.push(format!("LICENSES/{id}.txt: {message}")),
        }
    }
    let pending: Vec<(String, String)> = changes
        .iter()
        .filter(|change| !change.remove && is_reuse_toml(&change.rel))
        .map(|change| (change.rel.clone(), change.contents.clone()))
        .collect();
    let synced = crate::sync::plan_updates(&root, &pending);
    changes.retain(|change| !synced.blocked.iter().any(|rel| rel == &change.rel));
    for update in synced.updates {
        if let Some(change) = changes
            .iter_mut()
            .find(|change| change.rel == update.rel && !change.remove)
        {
            change.contents = update.contents;
            change.summary = format!("{}; {}", change.summary, update.summary);
        } else {
            changes.push(Change {
                rel: update.rel,
                contents: update.contents,
                summary: update.summary,
                remove: false,
            });
        }
    }
    errors.extend(synced.errors);
    if let Err(message) = attach_dep5(&root, &mut changes) {
        eprintln!("{message}");
        anyhow::bail!(message);
    }
    for error in &errors {
        eprintln!("{error}");
    }
    emit_report(&changes, &errors, request.dry_run);
    if request.dry_run || changes.is_empty() {
        if !errors.is_empty() {
            anyhow::bail!("annotate could not plan every selected file");
        }
        return Ok(());
    }
    let proceed = confirm_proceed(request.yes, "Apply these annotations? [y/N] ", false)?;
    if !proceed {
        println!("Aborted.");
        return Ok(());
    }
    for change in &changes {
        let result = if change.remove {
            let path = root.join(&change.rel);
            global_fs()
                .remove_file(&path)
                .with_context(|| format!("could not remove {}", change.rel))
        } else {
            write_project_file(&root, &change.rel, &change.contents)
        };
        if let Err(error) = result {
            let message = format!("{error:#}");
            eprintln!("{message}");
            errors.push(message);
        }
    }
    if !errors.is_empty() {
        anyhow::bail!("annotate did not update every selected file");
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

enum FilePlan {
    Write(Change),
    Skip,
    Reuse,
}

fn plan_file(
    rel: &str,
    path: &Path,
    style: AnnotateStyle,
    copyright: &str,
    licence: &str,
    explicit_copyright: bool,
    mode: NoticeMode,
) -> std::result::Result<FilePlan, String> {
    if style == AnnotateStyle::ReuseToml {
        return Ok(FilePlan::Reuse);
    }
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
        AnnotateStyle::ReuseToml => return Ok(FilePlan::Reuse),
    };
    if use_header {
        let comment = comment_style(rel)
            .ok_or_else(|| format!("no comment header for `{rel}`; use --style license-file"))?;
        if binary {
            return Err("binary file has no comment header".to_string());
        }
        return plan_notices(
            rel,
            &text,
            &comment,
            copyright,
            licence,
            explicit_copyright,
            mode,
            "add header",
        );
    }
    plan_sidecar(rel, path, copyright, licence, explicit_copyright, mode)
}

fn plan_notices(
    rel: &str,
    text: &str,
    comment: &Comment,
    copyright: &str,
    licence: &str,
    explicit_copyright: bool,
    mode: NoticeMode,
    empty_summary: &str,
) -> std::result::Result<FilePlan, String> {
    let (copyrights, licences) = notices(text);
    let has_licence = licences.iter().any(|item| item == licence);
    if copyrights.is_empty() && licences.is_empty() {
        let header = render_header(comment, copyright, licence);
        return Ok(FilePlan::Write(Change {
            rel: rel.to_string(),
            contents: prepend_header(text, &header),
            summary: empty_summary.to_string(),
            remove: false,
        }));
    }
    if mode == NoticeMode::Replace {
        return plan_replace(rel, text, comment, copyright, licence, explicit_copyright);
    }
    if copyrights.is_empty() {
        if !explicit_copyright {
            return Err(format!(
                "copyright holder required for `{rel}`; pass --copyright"
            ));
        }
        let index = first_tag_line(text, "SPDX-License-Identifier")
            .ok_or_else(|| format!("could not find a licence line in `{rel}`"))?;
        let copy_line = format_line(comment, &format!("SPDX-FileCopyrightText: {copyright}"));
        let mut contents = splice_line(text, index, &copy_line, true);
        let mut summary = "add copyright".to_string();
        if !has_licence && mode == NoticeMode::Augment {
            let licence_line = format_line(comment, &format!("SPDX-License-Identifier: {licence}"));
            contents = splice_line(&contents, index + 1, &licence_line, false);
            summary = format!("add copyright; add licence \"{licence}\"");
        }
        return Ok(FilePlan::Write(Change {
            rel: rel.to_string(),
            contents,
            summary,
            remove: false,
        }));
    }
    if has_licence {
        return Ok(FilePlan::Skip);
    }
    if licences.is_empty() || mode == NoticeMode::Augment {
        let anchor_tag = if licences.is_empty() {
            "SPDX-FileCopyrightText"
        } else {
            "SPDX-License-Identifier"
        };
        let line = format_line(comment, &format!("SPDX-License-Identifier: {licence}"));
        let index = last_tag_line(text, anchor_tag)
            .ok_or_else(|| format!("could not find an SPDX line in `{rel}`"))?;
        return Ok(FilePlan::Write(Change {
            rel: rel.to_string(),
            contents: splice_line(text, index, &line, false),
            summary: format!("add licence \"{licence}\""),
            remove: false,
        }));
    }
    Err(format!(
        "existing SPDX metadata in `{rel}` conflicts; use --augment or --replace"
    ))
}

fn plan_replace(
    rel: &str,
    text: &str,
    comment: &Comment,
    copyright: &str,
    licence: &str,
    explicit_copyright: bool,
) -> std::result::Result<FilePlan, String> {
    let (copyrights, licences) = notices(text);
    if copyrights.is_empty() && !explicit_copyright {
        return Err(format!(
            "copyright holder required for `{rel}`; pass --copyright"
        ));
    }
    if copyrights == [copyright.to_string()] && licences == [licence.to_string()] {
        return Ok(FilePlan::Skip);
    }
    Ok(FilePlan::Write(Change {
        rel: rel.to_string(),
        contents: replace_notice_lines(text, comment, copyright, licence),
        summary: format!(
            "replace copyright {} with \"{copyright}\"; replace licence {} with \"{licence}\"",
            quoted(&copyrights),
            quoted(&licences)
        ),
        remove: false,
    }))
}

fn replace_notice_lines(text: &str, comment: &Comment, copyright: &str, licence: &str) -> String {
    let trailing = text.ends_with('\n') || text.is_empty();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut inside = false;
    let mut drop_at = Vec::new();
    for (index, line) in lines.iter().enumerate() {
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
        if tag_value(line, "SPDX-FileCopyrightText").is_some()
            || tag_value(line, "SPDX-License-Identifier").is_some()
        {
            drop_at.push(index);
        }
    }
    let insert_at = drop_at.first().copied().unwrap_or(0);
    for index in drop_at.into_iter().rev() {
        lines.remove(index);
    }
    for (offset, line) in render_header(comment, copyright, licence)
        .into_iter()
        .enumerate()
    {
        lines.insert(insert_at + offset, line);
    }
    let mut out = lines.join("\n");
    if trailing {
        out.push('\n');
    }
    out
}

fn quoted(values: &[String]) -> String {
    if values.is_empty() {
        return "none".to_string();
    }
    values
        .iter()
        .map(|value| format!("\"{value}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

fn last_tag_line(text: &str, tag: &str) -> Option<usize> {
    tag_line(text, tag, true)
}

fn first_tag_line(text: &str, tag: &str) -> Option<usize> {
    tag_line(text, tag, false)
}

fn tag_line(text: &str, tag: &str, last: bool) -> Option<usize> {
    let mut found = None;
    let mut inside = false;
    for (index, line) in text.lines().enumerate() {
        if line.contains("SPDX-SnippetBegin") {
            inside = true;
            continue;
        }
        if line.contains("SPDX-SnippetEnd") {
            inside = false;
            continue;
        }
        if !inside && tag_value(line, tag).is_some() {
            found = Some(index);
            if !last {
                return found;
            }
        }
    }
    found
}

fn splice_line(text: &str, index: usize, new_line: &str, before: bool) -> String {
    let trailing = text.ends_with('\n') || text.is_empty();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let at = if before { index } else { index + 1 };
    lines.insert(at, new_line.to_string());
    let mut out = lines.join("\n");
    if trailing {
        out.push('\n');
    }
    out
}

fn plan_sidecar(
    rel: &str,
    path: &Path,
    copyright: &str,
    licence: &str,
    explicit_copyright: bool,
    mode: NoticeMode,
) -> std::result::Result<FilePlan, String> {
    let sidecar_rel = format!("{rel}.license");
    let sidecar = sidecar_path(path);
    let text = if sidecar.is_file() {
        std::fs::read_to_string(&sidecar).map_err(|_| format!("unreadable file {sidecar_rel}"))?
    } else {
        String::new()
    };
    plan_notices(
        &sidecar_rel,
        &text,
        &Comment::Bare,
        copyright,
        licence,
        explicit_copyright,
        mode,
        "add .license file",
    )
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

fn render_header(comment: &Comment, copyright: &str, licence: &str) -> Vec<String> {
    vec![
        format_line(comment, &format!("SPDX-FileCopyrightText: {copyright}")),
        format_line(comment, &format!("SPDX-License-Identifier: {licence}")),
    ]
}

fn format_line(comment: &Comment, body: &str) -> String {
    match comment {
        Comment::Line(prefix) => format!("{prefix} {body}"),
        Comment::Wrap(open, close) => format!("{open}{body}{close}"),
        Comment::Bare => body.to_string(),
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

fn plan_reuse_toml(
    root: &Path,
    paths: &[String],
    copyright: &str,
    licence: &str,
    override_reuse: bool,
    mode: NoticeMode,
) -> std::result::Result<Option<Change>, String> {
    let path = root.join("REUSE.toml");
    let mut doc = if path.is_file() {
        let text =
            std::fs::read_to_string(&path).map_err(|_| "unreadable REUSE.toml".to_string())?;
        text.parse::<toml_edit::DocumentMut>()
            .map_err(|_| "malformed REUSE.toml".to_string())?
    } else {
        let mut doc = toml_edit::DocumentMut::new();
        doc.insert("version", toml_edit::value(1_i64));
        doc
    };
    if doc.get("version").is_none() {
        doc.insert("version", toml_edit::value(1_i64));
    }
    let mut added = false;
    let mut details = Vec::new();
    for rel in paths {
        match upsert_annotation(&mut doc, rel, copyright, licence, override_reuse, mode)? {
            Upsert::Unchanged => {}
            Upsert::Added => added = true,
            Upsert::Detail(summary) => details.push(summary),
        }
    }
    if !added && details.is_empty() {
        return Ok(None);
    }
    let mut parts = Vec::new();
    if added {
        parts.push("update REUSE.toml".to_string());
    }
    parts.extend(details);
    Ok(Some(Change {
        rel: "REUSE.toml".to_string(),
        contents: ensure_spdx_header(&doc.to_string(), copyright, licence),
        summary: parts.join("; "),
        remove: false,
    }))
}

fn is_dep5(rel: &str) -> bool {
    rel == ".reuse/dep5" || rel.ends_with("/.reuse/dep5")
}

fn attach_dep5(root: &Path, changes: &mut Vec<Change>) -> std::result::Result<(), String> {
    let reuse_files: Vec<String> = changes
        .iter()
        .filter(|change| !change.remove && is_reuse_toml(&change.rel))
        .map(|change| change.rel.clone())
        .collect();
    let mut removals = Vec::new();
    for reuse_rel in reuse_files {
        let dep5_rel = dep5_beside(&reuse_rel);
        let path = root.join(&dep5_rel);
        if !path.is_file() {
            continue;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|_| format!("unreadable file {dep5_rel}"))?;
        let pieces = dep5_pieces(&dep5_rel, &text)?;
        let change = changes
            .iter_mut()
            .find(|change| change.rel == reuse_rel)
            .expect("REUSE.toml change");
        let mut doc = change
            .contents
            .parse::<toml_edit::DocumentMut>()
            .map_err(|_| format!("malformed {reuse_rel}"))?;
        for piece in &pieces {
            insert_dep5(&mut doc, piece)?;
        }
        let rendered = doc.to_string();
        let (copyrights, licences) = notices(&rendered);
        change.contents = if copyrights.is_empty() && licences.is_empty() {
            let header: String = change
                .contents
                .lines()
                .take_while(|line| line.starts_with('#'))
                .map(|line| format!("{line}\n"))
                .collect();
            format!("{header}{rendered}")
        } else {
            rendered
        };
        change.summary = format!("{}; convert {dep5_rel}", change.summary);
        removals.push(Change {
            rel: dep5_rel.clone(),
            contents: String::new(),
            summary: format!("remove {dep5_rel}"),
            remove: true,
        });
    }
    changes.extend(removals);
    Ok(())
}

fn is_reuse_toml(rel: &str) -> bool {
    rel == "REUSE.toml" || rel.ends_with("/REUSE.toml")
}

fn dep5_beside(reuse_rel: &str) -> String {
    match reuse_rel.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/.reuse/dep5"),
        None => ".reuse/dep5".to_string(),
    }
}

struct Dep5Piece {
    paths: Vec<String>,
    copyrights: Vec<String>,
    licence: Option<String>,
}

fn dep5_pieces(rel: &str, text: &str) -> std::result::Result<Vec<Dep5Piece>, String> {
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
    let mut pieces = Vec::new();
    for paragraph in paragraphs {
        let fields = dep5_fields(&paragraph);
        if !fields.iter().any(|(name, _)| name == "Files") {
            continue;
        }
        if fields
            .iter()
            .any(|(name, _)| name != "Files" && name != "Copyright" && name != "License")
        {
            return Err(format!(
                "cannot preserve `{rel}` semantics; leaving files unchanged"
            ));
        }
        let paths = fields
            .iter()
            .find(|(name, _)| name == "Files")
            .map(|(_, value)| {
                value
                    .split_whitespace()
                    .filter(|path| !path.is_empty())
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if paths.is_empty() {
            continue;
        }
        let copyrights = fields
            .iter()
            .find(|(name, _)| name == "Copyright")
            .map(|(_, value)| {
                value
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let licence = fields
            .iter()
            .find(|(name, _)| name == "License")
            .and_then(|(_, value)| value.lines().next())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        pieces.push(Dep5Piece {
            paths,
            copyrights,
            licence,
        });
    }
    Ok(pieces)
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

fn insert_dep5(
    doc: &mut toml_edit::DocumentMut,
    piece: &Dep5Piece,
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
    for table in array.iter() {
        if annotation_paths(table) != piece.paths {
            continue;
        }
        let same = spdx_values(table, "SPDX-FileCopyrightText") == piece.copyrights
            && spdx_values(table, "SPDX-License-Identifier")
                == piece.licence.clone().into_iter().collect::<Vec<_>>();
        if same {
            return Ok(());
        }
        return Err(format!(
            "cannot preserve `.reuse/dep5` semantics for `{}`; leaving files unchanged",
            piece.paths.join(", ")
        ));
    }
    let mut table = toml_edit::Table::new();
    if piece.paths.len() == 1 {
        table.insert("path", toml_edit::value(piece.paths[0].clone()));
    } else {
        table.insert("path", toml_edit::Item::Value(string_array(&piece.paths)));
    }
    if piece.copyrights.len() == 1 {
        table.insert(
            "SPDX-FileCopyrightText",
            toml_edit::value(piece.copyrights[0].clone()),
        );
    } else if !piece.copyrights.is_empty() {
        table.insert(
            "SPDX-FileCopyrightText",
            toml_edit::Item::Value(string_array(&piece.copyrights)),
        );
    }
    if let Some(licence) = &piece.licence {
        table.insert("SPDX-License-Identifier", toml_edit::value(licence));
    }
    array.push(table);
    Ok(())
}

fn string_array(values: &[String]) -> toml_edit::Value {
    let mut array = toml_edit::Array::new();
    for value in values {
        array.push(value);
    }
    toml_edit::Value::Array(array)
}

enum Upsert {
    Unchanged,
    Added,
    Detail(String),
}

fn ensure_spdx_header(body: &str, copyright: &str, licence: &str) -> String {
    let (copyrights, licences) = notices(body);
    if copyrights.is_empty() && licences.is_empty() {
        format!(
            "# SPDX-FileCopyrightText: {copyright}\n# SPDX-License-Identifier: {licence}\n{body}"
        )
    } else {
        body.to_string()
    }
}

fn upsert_annotation(
    doc: &mut toml_edit::DocumentMut,
    rel: &str,
    copyright: &str,
    licence: &str,
    override_reuse: bool,
    mode: NoticeMode,
) -> std::result::Result<Upsert, String> {
    let precedence = if override_reuse {
        "override"
    } else {
        "closest"
    };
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
    for table in array.iter_mut() {
        if !annotation_paths(table).iter().any(|path| path == rel) {
            continue;
        }
        let old_copy = spdx_values(table, "SPDX-FileCopyrightText");
        let old_licence = spdx_values(table, "SPDX-License-Identifier");
        let old_precedence = table
            .get("precedence")
            .and_then(toml_edit::Item::as_str)
            .unwrap_or("closest");
        let same = old_copy == [copyright.to_string()]
            && old_licence == [licence.to_string()]
            && old_precedence == precedence;
        if same {
            return Ok(Upsert::Unchanged);
        }
        if mode == NoticeMode::Replace {
            table.insert("SPDX-FileCopyrightText", toml_edit::value(copyright));
            table.insert("SPDX-License-Identifier", toml_edit::value(licence));
            if override_reuse {
                table.insert("precedence", toml_edit::value("override"));
            }
            return Ok(Upsert::Detail(format!(
                "replace `{rel}` copyright {} with \"{copyright}\"; replace licence {} with \"{licence}\"",
                quoted(&old_copy),
                quoted(&old_licence)
            )));
        }
        if mode == NoticeMode::Augment {
            if old_licence.iter().any(|item| item == licence) {
                return Ok(Upsert::Unchanged);
            }
            append_licence(table, licence);
            return Ok(Upsert::Detail(format!(
                "add licence \"{licence}\" to `{rel}`"
            )));
        }
        return Err(format!(
            "REUSE.toml annotation for `{rel}` conflicts; use --augment or --replace"
        ));
    }
    let mut table = toml_edit::Table::new();
    table.insert("path", toml_edit::value(rel));
    if override_reuse {
        table.insert("precedence", toml_edit::value("override"));
    }
    table.insert("SPDX-FileCopyrightText", toml_edit::value(copyright));
    table.insert("SPDX-License-Identifier", toml_edit::value(licence));
    array.push(table);
    Ok(Upsert::Added)
}

fn append_licence(table: &mut toml_edit::Table, licence: &str) {
    let mut array = toml_edit::Array::new();
    for value in spdx_values(table, "SPDX-License-Identifier") {
        array.push(value);
    }
    array.push(licence);
    table.insert(
        "SPDX-License-Identifier",
        toml_edit::Item::Value(toml_edit::Value::Array(array)),
    );
}

fn annotation_paths(table: &toml_edit::Table) -> Vec<String> {
    match table.get("path") {
        Some(item) => item_strings(item),
        None => Vec::new(),
    }
}

fn spdx_values(table: &toml_edit::Table, key: &str) -> Vec<String> {
    match table.get(key) {
        Some(item) => item_strings(item),
        None => Vec::new(),
    }
}

fn item_strings(item: &toml_edit::Item) -> Vec<String> {
    if let Some(text) = item.as_str() {
        return vec![text.to_string()];
    }
    item.as_array()
        .map(|array| {
            array
                .iter()
                .filter_map(toml_edit::Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn git_identity() -> Option<(String, Option<String>)> {
    let name = git_value("user.name")?;
    Some((name, git_value("user.email")))
}

fn git_value(key: &str) -> Option<String> {
    let output = std::process::Command::new("git")
        .args(["config", "--get", key])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?;
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn emit_report(changes: &[Change], errors: &[String], dry_run: bool) {
    if crate::config::invocation().json {
        let changes: Vec<_> = changes
            .iter()
            .map(|change| {
                serde_json::json!({
                    "path": change.rel,
                    "summary": change.summary,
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
        return;
    }
    if changes.is_empty() && errors.is_empty() {
        println!("No changes.");
        return;
    }
    print_plan(changes);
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
