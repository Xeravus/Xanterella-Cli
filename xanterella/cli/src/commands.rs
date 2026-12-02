use clap::{Parser, Subcommand};
use xanterella_core::{Xanterella, XanterellaInstall, xanterella::RealCommandRunner};

use crate::{
    execute::*,
    server::{
        import::import,
        requests::{request_check, request_clear, request_deployment, request_generate, request_wipe},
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
