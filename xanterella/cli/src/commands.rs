use clap::{CommandFactory, Parser, Subcommand, ValueEnum, value_parser};
use clap_complete::Shell;
use thiserror::Error;
use xanterella_core::{
    config::{
        NixChecking::{False, PauseFor, True},
        SettingKey, SettingValue,
    },
    prolyxena::ExtractError,
};
use crate::server::info::show_packages;

use crate::{
    execute::*,
    generation::show_generations,
    server::{
        import::{EndpointType, ImportError, import},
        info::{InfoError, show_hosts, show_modules, show_profiles, show_raw_files, show_templates},
        requests::{RequestError, request_check, request_clear, request_deployment, request_generate, request_wipe},
        settings::{SettingsError, change_setting, get_setting},
    },
};

#[derive(Debug, Error)]
pub enum CliError {
    #[error("Import Fehlgeschlagen: {0}")]
    Import(#[from] ImportError),
    #[error("Extraktion Fehlgeschlagen: {0}")]
    Extraction(#[from] ExtractError),
    #[error("Request Fehlgeschlagen: {0}")]
    Request(#[from] RequestError),
    #[error("Info fetching Fehlgeschlagen: {0}")]
    Info(#[from] InfoError),
    #[error("Settings: {0}")]
    Settings(#[from] SettingsError),
}

#[derive(Parser)]
#[command(name = "Xanterella")]
#[command(about = "Verwaltung der Nix & Nixos Configuration von Xanterella für einen und mehrere Hosts", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    Extract {
        #[arg(short, long)]
        flake: Option<String>,
    },
    #[command(alias = "create")]
    Add {
        #[arg(short = 'H', long)]
        hosts: bool,
        #[arg(short, long)]
        profiles: bool,
        #[arg(short, long)]
        modules: bool,
        #[arg(short, long)]
        templates: bool,
        #[arg(short, long)]
        raw: bool,
        #[arg(short = 'P', long)]
        packages: bool,
        #[arg(short, long)]
        all: bool,

        #[arg(short, long)]
        flake: Option<String>,

        #[arg(short, long)]
        url: Option<String>,
    },
    #[command(alias = "Import")]
    Update {
        #[arg(short = 'H', long)]
        hosts: bool,
        #[arg(short, long)]
        profiles: bool,
        #[arg(short, long)]
        modules: bool,
        #[arg(short, long)]
        templates: bool,
        #[arg(short, long)]
        raw: bool,
        #[arg(short = 'P', long)]
        packages: bool,
        #[arg(short, long)]
        all: bool,

        #[arg(short, long)]
        flake: Option<String>,

        #[arg(short, long)]
        url: Option<String>,
    },
    Clear {
        #[arg(short, long)]
        url: Option<String>,
    },
    Generate {
        #[arg(short, long)]
        url: Option<String>,
    },
    Wipe {
        #[arg(short, long)]
        url: Option<String>,
    },
    Check {
        #[arg(short, long)]
        url: Option<String>,
    },
    Deploy {
        #[arg(short, long)]
        url: Option<String>,

        hosts: Vec<String>,
    },
    #[command(alias = "runs")]
    Generations {
        url: Option<String>,

        #[command(subcommand)]
        action: CommandsGenerations,
    },
    #[command(alias = "config-info")]
    Info {
        #[arg(long)]
        url: Option<String>,

        #[command(subcommand)]
        action: CommandInfoActions,
        #[arg(value_enum, default_value_t = DisplayOption::Default)]
        display: DisplayOption,
    },
    #[command(alias = "setting")]
    Settings {
        #[arg(short, long)]
        url: Option<String>,

        #[command(subcommand)]
        action: CommandsSettingsActions,
    },
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },
}

#[derive(Clone, ValueEnum)]
pub enum DisplayOption {
    Simple,
    Default,
    Json,
    Toml,
}

#[derive(Subcommand)]
pub enum CommandsGenerations {
    Show {
        #[arg(value_enum, default_value_t = DisplayOption::Default)]
        display: DisplayOption,
    },
}

#[derive(Subcommand)]
pub enum CommandInfoActions {
    Hosts,
    Profiles,
    Modules,
    Templates,
    RawFiles,
    Packages,
}

#[derive(Subcommand)]
pub enum CommandsSettingsActions {
    Show {
        #[command(subcommand)]
        setting: CommandsSettingsActionsShow,
    },
    Change {
        #[command(subcommand)]
        setting: CommandsSettingsActionsChange,
    },
}

#[derive(Subcommand)]
pub enum CommandsSettingsActionsShow {
    FlakeCheck,
    GitProvider,
}

#[derive(Subcommand)]
pub enum CommandsSettingsActionsChange {
    FlakeCheck {
        #[command(subcommand)]
        action: CommandsSettingsActionsChangeFlakeCheck,
    },
}

#[derive(Subcommand)]
pub enum CommandsSettingsActionsChangeFlakeCheck {
    Enable,
    Disable,
    Pause {
        #[arg(value_parser = value_parser!(u8).range(1..))]
        runs: u8,
    },
}
#[allow(clippy::result_unit_err)]
pub async fn cli_parse() -> Result<(), CliError> {
    let cli = Cli::parse();
    match &cli.command {
        Commands::Extract {
            flake,
        } => {
            execute_extract(flake.as_deref()).await?;
        }
        Commands::Add {
            flake,
            url,
            hosts,
            profiles,
            modules,
            templates,
            raw,
            packages,
            all,
        } => {
            import(
                flake.as_deref(),
                url.as_deref(),
                hosts,
                profiles,
                modules,
                templates,
                raw,
                packages,
                all,
                EndpointType::Create,
            )
            .await?;
        }
        Commands::Update {
            flake,
            url,
            hosts,
            profiles,
            modules,
            templates,
            raw,
            packages,
            all,
        } => {
            import(
                flake.as_deref(),
                url.as_deref(),
                hosts,
                profiles,
                modules,
                templates,
                raw,
                packages,
                all,
                EndpointType::Update,
            )
            .await?;
        }
        Commands::Clear {
            url,
        } => {
            request_clear(url.as_deref()).await?;
        }
        Commands::Generate {
            url,
        } => {
            request_generate(url.as_deref()).await?;
        }
        Commands::Wipe {
            url,
        } => {
            request_wipe(url.as_deref()).await?;
        }
        Commands::Check {
            url,
        } => {
            request_check(url.as_deref()).await?;
        }
        Commands::Deploy {
            url,
            hosts,
        } => {
            request_deployment(url.as_deref(), hosts).await?;
        }
        Commands::Generations {
            url,
            action,
        } => match &action {
            CommandsGenerations::Show {
                display,
            } => {
                show_generations(url.as_deref(), display).await?;
            }
        },
        Commands::Info {
            url,
            action,
            display,
        } => match &action {
            CommandInfoActions::Hosts => {
                show_hosts(url.as_deref(), display).await?;
            }
            CommandInfoActions::Profiles => {
                show_profiles(url.as_deref(), display).await?;
            }
            CommandInfoActions::Modules => {
                show_modules(url.as_deref(), display).await?;
            }
            CommandInfoActions::Templates => {
                show_templates(url.as_deref(), display).await?;
            }
            CommandInfoActions::RawFiles => {
                show_raw_files(url.as_deref(), display).await?;
            }
            CommandInfoActions::Packages => {
                show_packages(url.as_deref(), display).await?;
            }
        },
        Commands::Settings {
            url,
            action,
        } => match &action {
            CommandsSettingsActions::Show {
                setting,
            } => match &setting {
                CommandsSettingsActionsShow::FlakeCheck => {
                    get_setting(url.as_deref(), SettingKey::FlakeCheck).await?;
                }
                CommandsSettingsActionsShow::GitProvider => {
                    get_setting(url.as_deref(), SettingKey::GitProvider).await?;
                }
            },
            CommandsSettingsActions::Change {
                setting,
            } => match &setting {
                CommandsSettingsActionsChange::FlakeCheck {
                    action,
                } => match &action {
                    CommandsSettingsActionsChangeFlakeCheck::Enable => {
                        change_setting(url.as_deref(), SettingValue::FlakeCheck(True)).await?;
                    }
                    CommandsSettingsActionsChangeFlakeCheck::Disable => {
                        change_setting(url.as_deref(), SettingValue::FlakeCheck(False)).await?;
                    }
                    CommandsSettingsActionsChangeFlakeCheck::Pause {
                        runs,
                    } => {
                        change_setting(url.as_deref(), SettingValue::FlakeCheck(PauseFor(*runs))).await?;
                    }
                },
            },
        },
        Commands::Completions {
            shell,
        } => {
            clap_complete::generate(*shell, &mut Cli::command(), "xanterella-cli", &mut std::io::stdout());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;
    #[test]
    fn verify_cli() {
        Cli::command().debug_assert();
    }
}
