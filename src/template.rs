use anyhow::{Context, Result};
use regex::Regex;
use std::sync::LazyLock;
use tera::{Context as TeraContext, Tera};

static RE_HTML_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)</?(?:p|div|br|li|h[1-6]|pre|blockquote|tr|ul|ol)\b[^>]*>").unwrap()
});
static RE_HTML_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());

pub(crate) fn html_to_markdown(html: &str) -> String {
    let html = RE_YEAR.replace_all(html, "&lt;year&gt;");
    let html = RE_AUTHOR.replace_all(&html, "&lt;author&gt;");
    let html = RE_HOLDERS.replace_all(&html, "&lt;copyright holder&gt;");
    let blocks = RE_HTML_BLOCK.replace_all(&html, "\n\n");
    let text = RE_HTML_TAG.replace_all(&blocks, "");
    let text = text
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lsquo;", "\u{2018}")
        .replace("&rsquo;", "\u{2019}")
        .replace("&ldquo;", "\u{201C}")
        .replace("&rdquo;", "\u{201D}")
        .replace("&nbsp;", " ")
        .replace("&copy;", "©")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–");
    text.split("\n\n")
        .map(|paragraph| paragraph.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|paragraph| !paragraph.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

static RE_YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<year>|&lt;year&gt;").unwrap());
static RE_AUTHOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<author>|&lt;author&gt;").unwrap());
static RE_HOLDERS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<copyright holders?>|&lt;copyright holders?&gt;").unwrap());

/// Render a license template with full context (company, email, date).
pub fn render_with_context(template: &str, ctx: &RenderContext) -> Result<String> {
    static RE_UNKNOWN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\{\{\s*([A-Za-z_][A-Za-z0-9_]*)\s*\}\}").unwrap());
    let recognized = ["year", "author", "company", "email", "date"];
    let mut protected = Vec::new();
    let mut safe_template = template.to_string();
    for matched in RE_UNKNOWN.find_iter(template) {
        let text = matched.as_str();
        let name = RE_UNKNOWN
            .captures(text)
            .and_then(|captures| captures.get(1))
            .map(|value| value.as_str())
            .unwrap_or("");
        if !recognized.contains(&name) {
            let sentinel = format!("__LICENCIFY_UNKNOWN_{}__", protected.len());
            protected.push((sentinel.clone(), text.to_string()));
            safe_template = safe_template.replace(text, &sentinel);
        }
    }

    // Step 1: Try Tera rendering for {{ year }}, {{ author }}, {{ company }}, etc.
    let mut tera_ctx = TeraContext::new();
    tera_ctx.insert("year", &ctx.year);
    tera_ctx.insert("author", &ctx.author);
    tera_ctx.insert("company", &ctx.company);
    tera_ctx.insert("email", &ctx.email);
    tera_ctx.insert("date", &ctx.date);
    let rendered = Tera::one_off(&safe_template, &tera_ctx, false)
        .context("Failed to render license template")?;

    // Step 2: Post-replace SPDX-style <year>, <author>, <copyright holders> placeholders
    let result = replace_spdx_placeholders(&rendered, &ctx.year, &ctx.author);
    let mut result = result;
    for (sentinel, original) in protected {
        result = result.replace(&sentinel, &original);
    }
    Ok(result)
}

/// Render an HTML template and convert its visible text to Markdown.
pub fn render_markdown_with_context(template: &str, ctx: &RenderContext) -> Result<String> {
    Ok(html_to_markdown(&render_with_context(template, ctx)?))
}

/// Full render context for template placeholders.
pub struct RenderContext {
    pub year: String,
    pub author: String,
    pub company: String,
    pub email: String,
    pub date: String,
}

/// Build a RenderContext with sensible defaults.
pub fn render_context(
    year: &str,
    author: &str,
    company: Option<&str>,
    email: Option<&str>,
) -> RenderContext {
    RenderContext {
        year: year.to_string(),
        author: author.to_string(),
        company: company.unwrap_or(author).to_string(),
        email: email.unwrap_or("").to_string(),
        date: chrono::Local::now().format("%Y-%m-%d").to_string(),
    }
}

/// Replace SPDX-style angle-bracket placeholders in licence text.
/// Handles both raw (`<year>`) and HTML-encoded (`&lt;year&gt;`) forms.
fn replace_spdx_placeholders(text: &str, year: &str, author: &str) -> String {
    let text = RE_YEAR.replace_all(text, year);
    let text = RE_AUTHOR.replace_all(&text, author);
    let text = RE_HOLDERS.replace_all(&text, author);
    text.into_owned()
}

/// Resolve the default year (current year).
pub fn default_year() -> String {
    chrono::Local::now().format("%Y").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(year: &str, author: &str) -> RenderContext {
        render_context(year, author, None, None)
    }

    #[test]
    fn render_replaces_year_placeholder() {
        let template = "Copyright {{ year }} Author";
        let result = render_with_context(template, &ctx("2024", "Alice")).unwrap();
        assert_eq!(result, "Copyright 2024 Author");
    }

    #[test]
    fn render_replaces_author_placeholder() {
        let template = "Copyright 2024 {{ author }}";
        let result = render_with_context(template, &ctx("2024", "Alice")).unwrap();
        assert_eq!(result, "Copyright 2024 Alice");
    }

    #[test]
    fn render_replaces_spdx_year_placeholder() {
        let template = "Copyright <year> Author";
        let result = render_with_context(template, &ctx("2024", "Alice")).unwrap();
        assert_eq!(result, "Copyright 2024 Author");
    }

    #[test]
    fn render_replaces_spdx_author_placeholder() {
        let template = "Copyright 2024 <author>";
        let result = render_with_context(template, &ctx("2024", "Alice")).unwrap();
        assert_eq!(result, "Copyright 2024 Alice");
    }

    #[test]
    fn render_replaces_copyright_holders_placeholder() {
        let template = "Copyright <copyright holders>";
        let result = render_with_context(template, &ctx("2024", "Alice")).unwrap();
        assert_eq!(result, "Copyright Alice");
    }

    #[test]
    fn render_handles_html_encoded_placeholders() {
        let template = "Copyright &lt;year&gt; &lt;author&gt;";
        let result = render_with_context(template, &ctx("2024", "Alice")).unwrap();
        assert_eq!(result, "Copyright 2024 Alice");
    }

    #[test]
    fn render_preserves_literal_text() {
        let template = "MIT License\n\nPermission is hereby granted...";
        let result = render_with_context(template, &ctx("2024", "Alice")).unwrap();
        assert_eq!(result, "MIT License\n\nPermission is hereby granted...");
    }

    #[test]
    fn default_year_returns_current_year() {
        let year = default_year();
        assert_eq!(year.len(), 4);
        assert!(year.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn render_with_context_replaces_company() {
        let template = "Copyright (C) {{ company }} - All Rights Reserved";
        let ctx = render_context("2024", "Alice", Some("Acme Corp"), Some("alice@acme.com"));
        let result = render_with_context(template, &ctx).unwrap();
        assert_eq!(result, "Copyright (C) Acme Corp - All Rights Reserved");
    }

    #[test]
    fn render_with_context_replaces_email() {
        let template = "Written by {{ author }} <{{ email }}>";
        let ctx = render_context("2024", "Alice", None, Some("alice@acme.com"));
        let result = render_with_context(template, &ctx).unwrap();
        assert_eq!(result, "Written by Alice <alice@acme.com>");
    }

    #[test]
    fn render_with_context_replaces_date() {
        let template = "Date: {{ date }}";
        let ctx = render_context("2024", "Alice", None, None);
        let result = render_with_context(template, &ctx).unwrap();
        assert!(result.starts_with("Date: 20"));
        assert_eq!(result.len(), "Date: 2024-01-01".len()); // YYYY-MM-DD
    }

    #[test]
    fn render_with_context_company_defaults_to_author() {
        let template = "Copyright {{ company }}";
        let ctx = render_context("2024", "Alice", None, None);
        let result = render_with_context(template, &ctx).unwrap();
        assert_eq!(result, "Copyright Alice");
    }

    #[test]
    fn render_proprietary_template_txt() {
        let tmpl = include_str!("../templates/licence/LicenseRef-Proprietary.tera");
        let ctx = render_context("2024", "Alice", Some("Acme Corp"), Some("alice@acme.com"));
        let result = render_with_context(tmpl, &ctx).unwrap();
        assert!(result.contains("Acme Corp"));
        assert!(result.contains("Alice"));
        assert!(result.contains("alice@acme.com"));
        assert!(result.contains("All Rights Reserved"));
        assert!(result.contains("Proprietary and confidential"));
    }

    #[test]
    fn render_proprietary_template_html() {
        let tmpl = include_str!("../templates/licence/LicenseRef-Proprietary.html.tera");
        let ctx = render_context("2024", "Alice", Some("Acme Corp"), Some("alice@acme.com"));
        let result = render_with_context(tmpl, &ctx).unwrap();
        assert!(result.contains("<pre>"));
        assert!(result.contains("</pre>"));
        assert!(result.contains("Acme Corp"));
        assert!(result.contains("All Rights Reserved"));
    }

    #[test]
    fn render_mit_template_html() {
        let tmpl = include_str!("../templates/licence/MIT.html.tera");
        let ctx = render_context("2024", "Alice", None, None);
        let result = render_with_context(tmpl, &ctx).unwrap();
        assert!(result.contains("<!DOCTYPE html>"));
        assert!(result.contains("MIT License"));
        assert!(result.contains("Permission is hereby granted"));
        // SPDX HTML uses semantic HTML (<p>, <div>), not <pre>
        assert!(result.contains("<p>MIT License</p>"));
    }

    #[test]
    fn render_mit_template_txt() {
        let tmpl = include_str!("../templates/licence/MIT.tera");
        let ctx = render_context("2024", "Alice", None, None);
        let result = render_with_context(tmpl, &ctx).unwrap();
        assert!(!result.contains("<pre>"));
        assert!(result.starts_with("MIT License"));
        assert!(result.contains("Permission is hereby granted"));
    }
}

#[cfg(test)]
mod markdown_tests {
    use super::*;

    #[test]
    fn markdown_conversion_preserves_visible_html_wording() {
        assert_eq!(
            html_to_markdown("<p>Terms &amp; conditions</p><p>All rights reserved.</p>"),
            "Terms & conditions\n\nAll rights reserved."
        );
    }

    #[test]
    fn markdown_conversion_runs_after_template_rendering() {
        let ctx = render_context("2026", "Alice", None, None);

        let rendered = render_markdown_with_context("<p>Terms for {{ author }}</p>", &ctx).unwrap();

        assert_eq!(rendered, "Terms for Alice");
    }
}
