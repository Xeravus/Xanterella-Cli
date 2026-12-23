use std::process::ExitCode;

use xanterella_cli::commands::cli_parse;

#[tokio::main]

async fn main() -> ExitCode {
    match cli_parse().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{}", err);

            ExitCode::FAILURE
        }
    }
}
