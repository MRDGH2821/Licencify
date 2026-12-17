use std::path::PathBuf;

use crate::cli::AnnotateStyle;

pub fn cmd_annotate(
    paths: Vec<PathBuf>,
    licence: Vec<String>,
    author: Option<String>,
    year: Option<String>,
    style: AnnotateStyle,
    override_reuse: bool,
    yes: bool,
) -> anyhow::Result<()> {
    crate::annotate::annotate(crate::annotate::Request {
        paths,
        licence,
        author,
        year,
        style,
        override_reuse,
        yes,
    })
}
