use crate::licence_name::LicenceName;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;

/// Locate existing primary licence files. Fails if multiple candidate files exist.
pub fn detect_primary(fs: &dyn crate::fs::Fs) -> anyhow::Result<Option<PathBuf>> {
    let primaries: Vec<PathBuf> = LicenceName::primary_variants()
        .into_iter()
        .filter(|path| fs.exists(path))
        .collect();
    if primaries.len() > 1 {
        anyhow::bail!(
            "Multiple primary licence files ({}); not changing any files",
            primaries
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    Ok(primaries.into_iter().next())
}

/// Ask before mutating. `--yes` skips the prompt.
/// A non-interactive stdin does not approve the change.
/// An empty answer accepts when `default_yes` is set, and declines otherwise.
pub fn confirm_proceed(yes: bool, prompt: &str, default_yes: bool) -> anyhow::Result<bool> {
    if yes {
        return Ok(true);
    }
    if crate::config::invocation().no_input {
        if default_yes {
            return Ok(true);
        }
        return Err(crate::runtime::usage(format!(
            "Refusing to prompt. Re-run with --yes to confirm: {prompt}"
        )));
    }
    if !std::io::stdin().is_terminal() {
        return Err(crate::runtime::usage(format!(
            "Refusing to prompt. Re-run with --yes to confirm: {prompt}"
        )));
    }
    eprint!("{prompt}");
    std::io::stderr().flush()?;
    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;
    let answer = input.trim();
    if answer.is_empty() {
        return Ok(default_yes);
    }
    Ok(answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes"))
}
