mod annotate;
mod author;
pub mod cli;
mod commands;
pub mod config;
mod detect;
pub mod fs;
mod licence_name;
mod licences;
mod nested_config;
mod process;
mod project;
mod provider;
mod readme;
mod resolution;
mod reuse_check;
mod runtime;
mod spdx;
mod sync;
mod template;

use clap::Parser;
use cli::{Cli, Commands};

/// `--update-readme` forces an update and `--no-update-readme` forces a skip.
/// Neither flag leaves the choice to configuration.
fn readme_override(enable: bool, disable: bool) -> Option<bool> {
    if disable {
        Some(false)
    } else if enable {
        Some(true)
    } else {
        None
    }
}

/// `--update-manifest` forces an update and `--no-update-manifest` forces a skip.
/// Neither flag leaves the choice to configuration.
fn manifest_override(enable: bool, disable: bool) -> Option<bool> {
    if disable {
        Some(false)
    } else if enable {
        Some(true)
    } else {
        None
    }
}

pub fn main() -> anyhow::Result<()> {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            if error.to_string().contains("'-Y'") {
                eprintln!("`-Y` was removed. Use `-y` or `--yes`.");
                std::process::exit(2);
            }
            error.exit();
        }
    };
    if cli.config_target.is_some() {
        return Err(runtime::usage(
            "`--config-target` was removed. Use `config set` with `--local`, `--global`, or `--annotation`.",
        ));
    }
    let yes = match &cli.command {
        Commands::Annotate { yes, .. }
        | Commands::Sync { yes, .. }
        | Commands::Init { yes, .. }
        | Commands::Readme {
            action: cli::ReadmeAction::Update { yes, .. },
        } => *yes,
        _ => false,
    };
    config::set_cli_context(config::CliContext {
        verbose: cli.verbose,
        quiet: cli.quiet,
        yes,
        no_input: cli.no_input || runtime::no_input_from_env(),
        json: cli.json,
        config_target: None,
    });

    match cli.command {
        Commands::Add { .. } => removed("add", "init"),
        Commands::Apply { .. } => removed("apply", "init"),
        Commands::Update { .. } => removed("update", "annotate"),
        Commands::Scan { .. } => removed("scan", "check"),
        Commands::List { .. } => removed("list", "licence list"),
        Commands::Search { .. } => removed("search", "licence search"),
        Commands::Detect { .. } => removed("detect", "licence detect"),
        Commands::Schema { .. } => Err(runtime::usage(
            "`schema` was removed. The JSON Schema is `schema/config.json`; there is no schema command.",
        )),
        Commands::Init {
            paths,
            update_manifest,
            no_update_manifest,
            update_readme,
            no_update_readme,
            dry_run,
            yes,
        } => commands::cmd_init(
            paths,
            manifest_override(update_manifest, no_update_manifest),
            readme_override(update_readme, no_update_readme),
            dry_run,
            yes,
        ),
        Commands::Licence { action } => commands::cmd_licence(action),
        Commands::Cache { action } => commands::cmd_cache(action),
        Commands::Check { paths } => commands::cmd_check(paths),
        Commands::Readme { action } => match action {
            cli::ReadmeAction::Check { path } => commands::cmd_readme_check(path),
            cli::ReadmeAction::Update { path, dry_run, yes } => {
                commands::cmd_readme_update(path, dry_run, yes)
            }
        },
        Commands::Annotate {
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
        } => commands::cmd_annotate(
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
        ),
        Commands::Sync { dry_run, yes } => commands::cmd_sync(dry_run, yes),
        Commands::Report {
            output,
            creator_person,
            creator_organization,
        } => commands::cmd_report(output, creator_person, creator_organization),
        Commands::Config { action } => commands::cmd_config(action),
    }
}

fn removed(command: &str, replacement: &str) -> anyhow::Result<()> {
    Err(runtime::usage(format!(
        "`{command}` was removed. Use `{replacement}`."
    )))
}

pub fn report_error(err: &anyhow::Error) -> i32 {
    let code = runtime::exit_code(err);
    if err
        .chain()
        .any(|cause| cause.downcast_ref::<runtime::Compliance>().is_some())
    {
        return code;
    }
    eprintln!("{}", runtime::paint_error(&format!("Error: {err:?}")));
    code
}
