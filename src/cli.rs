use clap::{Parser, Subcommand, ValueEnum};
use std::fmt;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "licencify",
    about = "Add open-source licenses to projects",
    version,
    after_help = "Examples:\n  licencify init\n  licencify licence add MIT --author \"Ada Lovelace\" --year 2026\n  licencify licence list --limit 20\n  licencify config get licence"
)]
pub struct Cli {
    /// Report each resolved setting's source without printing its value
    #[arg(short, long, global = true, conflicts_with = "quiet")]
    pub verbose: bool,

    /// Suppress non-error warnings
    #[arg(short, long, global = true, conflicts_with = "verbose")]
    pub quiet: bool,

    /// Never prompt; exit 2 when required input is missing
    #[arg(long, global = true)]
    pub no_input: bool,

    /// Print structured data on stdout
    #[arg(long, global = true)]
    pub json: bool,

    /// Removed. Use `config set` with `--local`, `--global`, or `--annotation`.
    #[arg(long, global = true, hide = true, value_name = "TARGET")]
    pub config_target: Option<String>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum LicenseFormat {
    /// Plain text (licenseText)
    Txt,
    /// HTML (licenseTextHtml)
    Html,
    /// Markdown (converted from licenseTextHtml)
    Md,
}

impl fmt::Display for LicenseFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LicenseFormat::Txt => write!(f, "txt"),
            LicenseFormat::Html => write!(f, "html"),
            LicenseFormat::Md => write!(f, "md"),
        }
    }
}

/// Where `annotate` records copyright and licence metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum AnnotateStyle {
    /// Comment header when the file format supports one, otherwise a `.license` file.
    Auto,
    /// SPDX comment header.
    Header,
    /// Adjacent `.license` file.
    LicenseFile,
    /// `REUSE.toml` annotation.
    ReuseToml,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Discover licences and SPDX exceptions
    #[command(
        visible_alias = "license",
        after_help = "Examples:\n  licencify licence list --limit 20\n  licencify licence show MIT\n  licencify licence detect LICENSE --exceptions"
    )]
    Licence {
        #[command(subcommand)]
        action: LicenceAction,
    },

    #[command(
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    Add {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    /// Check or update the Markdown README licence section
    #[command(
        after_help = "Examples:\n  licencify readme check\n  licencify readme check README.md --json\n  licencify readme update --dry-run\n  licencify readme update --yes"
    )]
    Readme {
        #[command(subcommand)]
        action: ReadmeAction,
    },

    /// Create the shared project config and licence files
    #[command(
        after_help = "Examples:\n  licencify init\n  licencify init src --update-manifest\n  licencify init --update-readme --yes\n  licencify init --dry-run"
    )]
    Init {
        /// Files or directories to include. Omit to set up the whole project.
        #[arg(value_name = "PATH")]
        paths: Vec<PathBuf>,

        /// Update package manifests
        #[arg(long, action = clap::ArgAction::SetTrue, conflicts_with = "no_update_manifest")]
        update_manifest: bool,

        /// Leave package manifests unchanged, even when configuration enables updates
        #[arg(long, action = clap::ArgAction::SetTrue, conflicts_with = "update_manifest")]
        no_update_manifest: bool,

        /// Add or refresh the README licence badge and section
        #[arg(long, action = clap::ArgAction::SetTrue, conflicts_with = "no_update_readme")]
        update_readme: bool,

        /// Leave the README unchanged, even when configuration enables updates
        #[arg(long, action = clap::ArgAction::SetTrue, conflicts_with = "update_readme")]
        no_update_readme: bool,

        /// Show the planned writes and do not change files
        #[arg(short = 'n', long)]
        dry_run: bool,

        /// Apply the planned writes without prompting
        #[arg(short = 'y', long)]
        yes: bool,
    },

    /// Check REUSE 3.3 compliance without writing files
    #[command(
        after_help = "Examples:\n  licencify check\n  licencify check src/lib.rs\n  licencify check --json"
    )]
    Check {
        /// Files or directories to check. Omit to check the whole project.
        #[arg(value_name = "PATH")]
        paths: Vec<PathBuf>,
    },

    /// Add copyright and licence metadata to covered files
    #[command(
        after_help = "Examples:\n  licencify annotate src/lib.rs --licence MIT --author \"Ada Lovelace\" --yes\n  licencify annotate --style header --licence Apache-2.0 --author \"Ada Lovelace\" --year 2026 --yes\n  licencify annotate src --licence MIT --author \"Ada Lovelace\" --yes"
    )]
    Annotate {
        /// Files or directories to annotate. Omit to annotate every covered file.
        #[arg(value_name = "PATH")]
        paths: Vec<PathBuf>,

        /// SPDX licence expression. Repeatable flags are rejected instead of guessing AND or OR.
        #[arg(long = "licence", visible_alias = "license", action = clap::ArgAction::Append)]
        licence: Vec<String>,

        /// Copyright holder. Git user.name is used only after explicit acceptance.
        #[arg(short, long)]
        author: Option<String>,

        /// Copyright year. Defaults to the current year.
        #[arg(long)]
        year: Option<String>,

        /// Full SPDX copyright notice. Required to complete a licence-only file.
        #[arg(long)]
        copyright: Option<String>,

        /// Where to record the metadata.
        #[arg(long, value_enum, default_value = "auto")]
        style: AnnotateStyle,

        /// Write new REUSE.toml entries with precedence = "override".
        #[arg(long)]
        override_reuse: bool,

        /// Add the licence and keep the copyright and licence lines already in the file.
        #[arg(long, conflicts_with = "replace")]
        augment: bool,

        /// Replace copyright and licence lines. The preview shows the old and new values.
        #[arg(long, conflicts_with = "augment")]
        replace: bool,

        /// Show the planned writes and do not change files.
        #[arg(short = 'n', long)]
        dry_run: bool,

        /// Apply the planned writes without prompting.
        #[arg(short = 'y', long)]
        yes: bool,
    },

    /// Copy REUSE declarations from licencify.toml into REUSE.toml
    #[command(
        after_help = "Examples:\n  licencify sync\n  licencify sync --dry-run\n  licencify sync --yes"
    )]
    Sync {
        /// Show the planned writes and do not change files.
        #[arg(short = 'n', long)]
        dry_run: bool,

        /// Apply the planned writes without prompting.
        #[arg(short = 'y', long)]
        yes: bool,
    },

    /// Write an SPDX 2.3 tag-value report
    #[command(
        after_help = "Examples:\n  licencify report\n  licencify report --output project.spdx\n  licencify report --creator-person \"Ada Lovelace\" --creator-organization \"Example\""
    )]
    Report {
        /// Write the report to this file instead of stdout
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Add a Creator: Person entry
        #[arg(long, value_name = "NAME")]
        creator_person: Option<String>,

        /// Add a Creator: Organization entry
        #[arg(long, value_name = "NAME")]
        creator_organization: Option<String>,
    },

    #[command(
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    Apply {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    #[command(
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    List {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    #[command(
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    Search {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    #[command(
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    Detect {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    #[command(
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    Scan {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    #[command(
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    Schema {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    #[command(
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    Update {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    /// Manage the global SPDX detail cache
    #[command(after_help = "Examples:\n  licencify cache\n  licencify cache update")]
    Cache {
        #[command(subcommand)]
        action: Option<CacheAction>,
    },

    /// Manage configuration
    #[command(after_help = "Examples:\n  licencify config list\n  licencify config get licence")]
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum ReadmeAction {
    /// Report whether the README licence section is out of date
    Check {
        /// README to check. Omit to use the Markdown README in the project root.
        #[arg(value_name = "PATH")]
        path: Option<PathBuf>,
    },

    /// Update the managed licence section
    Update {
        /// README to update. Omit to use the Markdown README in the project root.
        #[arg(value_name = "PATH")]
        path: Option<PathBuf>,

        /// Show the planned change and do not write the file
        #[arg(short = 'n', long)]
        dry_run: bool,

        /// Apply the change without prompting
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum CacheAction {
    /// Clear all cached SPDX details
    Clear {
        /// Skip confirmation
        #[arg(short = 'y', long)]
        yes: bool,
        /// Show the cache location and planned removal without deleting it
        #[arg(short = 'n', long)]
        dry_run: bool,
    },

    /// Removed. Use `cache`.
    #[command(
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    Info {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    /// Removed. Use `cache fetch`.
    #[command(
        name = "fetch-all",
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    FetchAll {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    /// Refresh licenses.json only without downloading licence bodies
    Update,

    /// Download uncached detail JSON from SPDX
    Fetch {
        /// SPDX licence identifier. If omitted, downloads every uncached detail.
        id: Option<String>,
    },
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum LicenceAction {
    /// List SPDX licences
    List {
        #[arg(long)]
        osi_only: bool,
        #[arg(long)]
        fsf_only: bool,
        #[arg(short, long)]
        limit: Option<usize>,
        #[arg(long)]
        exceptions: bool,
    },
    /// Search licence names or IDs
    Search {
        query: String,
        #[arg(long)]
        osi_only: bool,
        #[arg(long)]
        fsf_only: bool,
        #[arg(short, long)]
        limit: Option<usize>,
        #[arg(long)]
        exceptions: bool,
    },
    /// Show SPDX licence or exception details
    Show {
        id: String,
        #[arg(long)]
        exceptions: bool,
    },
    /// Add licence text files under LICENSES/
    #[command(
        after_help = "Examples:\n  licencify licence add MIT --year 2026 --yes\n  licencify licence add Apache-2.0 --author \"Ada Lovelace\" --format txt\n  licencify licence add MIT --dry-run"
    )]
    Add {
        #[arg(value_name = "ID")]
        ids: Vec<String>,
        #[arg(long)]
        year: Option<String>,
        #[arg(long)]
        author: Option<String>,
        #[arg(long)]
        company: Option<String>,
        #[arg(long)]
        email: Option<String>,
        #[arg(long, value_enum, default_value = "txt")]
        format: LicenseFormat,
        /// Preview the licence files and write nothing
        #[arg(short = 'n', long, conflicts_with = "yes")]
        dry_run: bool,
        /// Write the licence files without prompting
        #[arg(short = 'y', long)]
        yes: bool,
    },
    /// Detect licence or proprietary text in a file
    Detect {
        file: Option<PathBuf>,
        #[arg(long)]
        exceptions: bool,
    },
}

#[derive(Subcommand)]
pub enum ConfigAction {
    /// Removed. Use `init`.
    #[command(
        hide = true,
        trailing_var_arg = true,
        allow_hyphen_values = true,
        disable_help_flag = true
    )]
    Init {
        #[arg(
            value_name = "ARGS",
            allow_hyphen_values = true,
            trailing_var_arg = true
        )]
        _args: Vec<String>,
    },

    /// Print one effective configuration value
    Get {
        key: String,

        /// Project-relative file used to resolve `[[annotations]]`
        #[arg(long)]
        path: Option<String>,
    },

    /// Show loaded files and effective values
    List {
        /// Project-relative file used to resolve `[[annotations]]`
        #[arg(long)]
        path: Option<String>,
    },

    /// Set one configuration value
    Set {
        assignment: String,

        /// Upsert `[annotations.licencify]` for this path pattern
        #[arg(long)]
        annotation: Option<String>,

        /// Write the local override instead of the shared file
        #[arg(long, conflicts_with = "global")]
        local: bool,

        /// Write the global user config instead of the project file
        #[arg(long, conflicts_with = "local")]
        global: bool,
    },

    /// Convert unversioned and `[[subdirs]]` config to `version = 1`
    Migrate {
        /// Preview the migration and write nothing
        #[arg(short = 'n', long, conflicts_with = "yes")]
        dry_run: bool,

        /// Apply the migration without prompting
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::{Cli, Commands};
    use clap::Parser;

    #[test]
    fn init_readme_flags_enable_disable_and_conflict() {
        let enabled = Cli::try_parse_from(["licencify", "init", "--update-readme"]).unwrap();
        assert!(matches!(
            enabled.command,
            Commands::Init {
                update_readme: true,
                no_update_readme: false,
                ..
            }
        ));

        let disabled = Cli::try_parse_from(["licencify", "init", "--no-update-readme"]).unwrap();
        assert!(matches!(
            disabled.command,
            Commands::Init {
                update_readme: false,
                no_update_readme: true,
                ..
            }
        ));

        let unset = Cli::try_parse_from(["licencify", "init"]).unwrap();
        assert!(matches!(
            unset.command,
            Commands::Init {
                update_readme: false,
                no_update_readme: false,
                ..
            }
        ));

        assert!(
            Cli::try_parse_from(["licencify", "init", "--update-readme", "--no-update-readme",])
                .is_err()
        );
    }

    #[test]
    fn removed_commands_keep_their_arguments() {
        let add = Cli::try_parse_from(["licencify", "add", "MIT", "--yes"]).unwrap();
        assert!(
            matches!(add.command, Commands::Add { _args: ref args } if args.as_slice() == ["MIT", "--yes"])
        );
        let target =
            Cli::try_parse_from(["licencify", "--config-target", "shared", "check"]).unwrap();
        assert_eq!(target.config_target.as_deref(), Some("shared"));
    }

    #[test]
    fn licence_group_and_alias_parse() {
        use super::LicenceAction;
        let licence =
            Cli::try_parse_from(["licencify", "licence", "detect", "LICENSE", "--exceptions"])
                .unwrap();
        assert!(matches!(
            licence.command,
            Commands::Licence {
                action: LicenceAction::Detect {
                    file: Some(ref file),
                    exceptions: true,
                }
            } if file == "LICENSE"
        ));

        let alias = Cli::try_parse_from(["licencify", "license", "list"]).unwrap();
        assert!(matches!(
            alias.command,
            Commands::Licence {
                action: LicenceAction::List { .. }
            }
        ));
    }

    #[test]
    fn cache_commands_parse_expected_variants() {
        use super::CacheAction;

        let bare = Cli::try_parse_from(["licencify", "cache"]).unwrap();
        assert!(matches!(bare.command, Commands::Cache { action: None }));

        let clear = Cli::try_parse_from(["licencify", "cache", "clear"]).unwrap();
        assert!(matches!(
            clear.command,
            Commands::Cache {
                action: Some(CacheAction::Clear {
                    yes: false,
                    dry_run: false,
                })
            }
        ));

        let update = Cli::try_parse_from(["licencify", "cache", "update"]).unwrap();
        assert!(matches!(
            update.command,
            Commands::Cache {
                action: Some(CacheAction::Update)
            }
        ));

        let fetch_all = Cli::try_parse_from(["licencify", "cache", "fetch"]).unwrap();
        assert!(matches!(
            fetch_all.command,
            Commands::Cache {
                action: Some(CacheAction::Fetch { id: None })
            }
        ));

        let fetch_one = Cli::try_parse_from(["licencify", "cache", "fetch", "MIT"]).unwrap();
        assert!(matches!(
            fetch_one.command,
            Commands::Cache {
                action: Some(CacheAction::Fetch {
                    id: Some(ref id)
                })
            } if id == "MIT"
        ));
    }
}
