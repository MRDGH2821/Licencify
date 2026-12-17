use anyhow::Result;
use std::path::PathBuf;

pub fn cmd_check(paths: Vec<PathBuf>) -> Result<()> {
    crate::reuse_check::check(&paths)
}
