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
    let cli = Cli::parse();
    let yes = match &cli.command {
        Commands::Add { yes, .. }
        | Commands::Update { yes, .. }
        | Commands::Apply { yes, .. }
        | Commands::Annotate { yes, .. }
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
        config_target: cli.config_target.map(|target| match target {
            cli::ConfigTargetChoice::Shared => config::ConfigWriteTarget::SharedDefaults,
            cli::ConfigTargetChoice::Subdir => config::ConfigWriteTarget::ExactSubdir,
        }),
    });

    match cli.command {
        Commands::Add {
            spdx,
            author,
            company,
            email,
            year,
            format,
            yes,
            permit_promotion,
            update_readme,
            no_file,
            no_update_readme,
        } => commands::cmd_add(
            spdx.as_deref(),
            author,
            company,
            email,
            year,
            format,
            yes,
            permit_promotion,
            readme_override(update_readme, no_update_readme),
            no_file,
        ),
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
        Commands::List {
            osi_only,
            fsf_only,
            limit,
        } => commands::cmd_list(osi_only, fsf_only, limit),
        Commands::Search {
            query,
            osi_only,
            fsf_only,
        } => commands::cmd_search(&query, osi_only, fsf_only),
        Commands::Apply {
            ids,
            root,
            yes,
            permit_promotion,
            no_file,
            update_manifest,
            no_update_manifest,
            update_readme,
            no_update_readme,
        } => commands::cmd_apply(
            &ids,
            root,
            yes,
            permit_promotion,
            readme_override(update_readme, no_update_readme),
            manifest_override(update_manifest, no_update_manifest),
            no_file,
        ),
        Commands::Detect { file, exceptions } => commands::cmd_detect(file.as_deref(), exceptions),
        Commands::Licence { action } => commands::cmd_licence(action),
        Commands::Scan { id } => commands::cmd_scan(id.as_deref()),
        Commands::Update {
            spdx,
            author,
            company,
            email,
            year,
            format,
            yes,
            permit_promotion,
            update_readme,
            no_file,
            no_update_readme,
        } => commands::cmd_update(
            &spdx,
            author,
            company,
            email,
            year,
            format,
            yes,
            permit_promotion,
            readme_override(update_readme, no_update_readme),
            no_file,
        ),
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
