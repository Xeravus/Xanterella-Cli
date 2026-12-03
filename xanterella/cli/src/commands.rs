use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use xanterella_core::{Xanterella, XanterellaInstall, xanterella::RealCommandRunner};

use crate::{
    execute::*,
    server::{
        import::import,
        requests::{request_check, request_clear, request_deployment, request_generate, request_wipe},
        settings::settings_nixchecking,
    },
};

#[derive(Parser)]
#[command(name = "Xanterella")]
#[command(about = "Verwaltung der Nix & Nixos Configuration von Xanterella für einen und mehrere Hosts", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    Ping {
        ip: String,
    },
    Extract {
        #[arg(short, long)]
        flake: Option<String>,
    },
    Import {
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
    Setting {
        #[arg(short, long)]
        url: Option<String>,

        #[arg(short, long, alias("show"))]
        list: bool,
        #[arg(short = 'y', long = "yes", alias("check"), conflicts_with("check_false"))]
        check_true: bool,

        #[arg(short = 'n', long = "no", alias("skip-check"), conflicts_with("pause_for"))]
        check_false: bool,

        #[arg(short = 'p', long = "pause_for", alias("skip-for"), value_name = "Number", conflicts_with("check_true"))]
        pause_for: Option<i8>,
    },
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },
}

pub async fn cli_parse() {
    let cli = Cli::parse();
    match &cli.command {
        Commands::Ping {
            ip,
        } => {
            let xanterella = Xanterella::new(RealCommandRunner);
            let mut installer = XanterellaInstall::new(xanterella);
            installer.set_ip(ip);
            let _ = installer.ping();
        }
        Commands::Extract {
            flake,
        } => {
            execute_extract(flake.as_deref()).await;
        }
        Commands::Import {
            flake,
            url,
            hosts,
            profiles,
            modules,
            templates,
            raw,
            all,
        } => {
            import(flake.as_deref(), url.as_deref(), hosts, profiles, modules, templates, raw, all).await;
        }
        Commands::Clear {
            url,
        } => {
            let _ = request_clear(url.as_deref()).await;
        }
        Commands::Generate {
            url,
        } => {
            let _ = request_generate(url.as_deref()).await;
        }
        Commands::Wipe {
            url,
        } => {
            let _ = request_wipe(url.as_deref()).await;
        }
        Commands::Check {
            url,
        } => {
            let _ = request_check(url.as_deref()).await;
        }
        Commands::Deploy {
            url,
            hosts,
        } => {
            let _ = request_deployment(url.as_deref(), hosts).await;
        }
        Commands::Setting {
            url,
            list,
            check_true,
            check_false,
            pause_for,
        } => {
            let _ = settings_nixchecking(url.as_deref(), check_true, check_false, pause_for.as_ref(), list).await;
        }
        Commands::Completions {
            shell,
        } => {
            clap_complete::generate(*shell, &mut Cli::command(), "xanterella-cli", &mut std::io::stdout());
        }
    }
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
