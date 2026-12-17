use std::path::PathBuf;

use crate::cli::AnnotateStyle;

pub fn cmd_annotate(
    paths: Vec<PathBuf>,
    licence: Vec<String>,
    author: Option<String>,
    year: Option<String>,
    copyright: Option<String>,
    style: AnnotateStyle,
    override_reuse: bool,
    augment: bool,
    replace: bool,
    dry_run: bool,
    yes: bool,
) -> anyhow::Result<()> {
    crate::annotate::annotate(crate::annotate::Request {
        paths,
        licence,
        author,
        year,
        copyright,
        style,
        override_reuse,
        augment,
        replace,
        dry_run,
        yes,
    })
}
