use chrono::DateTime;
use comfy_table::{Cell, Table, presets::NOTHING};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tabled::{
    builder::Builder,
    settings::{Color, Style, object::Rows},
};
use xanterella_core::{
    Xanterella,
    database::db::{DBGeneration, GenerationStatus},
    xanterella::{Device, RealCommandRunner},
};

use crate::{commands::DisplayOption, get_url, server::info::InfoError};

#[derive(Deserialize, Serialize)]

pub struct GenerationsList {
    generations: Vec<DBGeneration>,
}

#[allow(clippy::result_unit_err)]

pub async fn show_generations(url: Option<&str>, display: &DisplayOption) -> Result<(), InfoError> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);

    let client = Client::new();

    let response = client
        .get(format!("http://{}/generations/list", get_url(url, &config)))
        .send()
        .await
        .map_err(|source| InfoError::Request {
            source,
        })?
        .error_for_status()
        .map_err(|source| InfoError::Request {
            source,
        })?;

    if response.status().is_success() {
        eprintln!("Generation extracted");

        let list = response.json::<GenerationsList>().await.map_err(|source| InfoError::Request {
            source,
        })?;

        if list.generations.is_empty() {
            eprintln!("Keine Einträge");

            return Ok(());
        }

        match display {
            DisplayOption::Simple => {
                let mut table = Table::new();

                table.load_style(NOTHING).set_header(["ID", "STATUS", "START"]);

                for run in list.generations.into_iter().rev() {
                    table.add_row([
                        Cell::new(run.id),
                        Cell::new(run.status.to_str()),
                        Cell::new(
                            DateTime::from_timestamp(run.date, 0)
                                .map(|dt| dt.format("%d.%m.%Y %H:%M:%S").to_string())
                                .unwrap_or_else(|| format!("Ungültiger Zeitstempel ({})", run.date)),
                        ),
                    ]);
                }

                println!("{}", table);
            }
            DisplayOption::Default => {
                let mut builder = Builder::default();

                builder.push_record(["ID", "STATUS", "START"]);

                for run in list.generations.clone().into_iter().rev() {
                    builder.push_record([
                        run.id.to_string(),
                        run.status.to_string(),
                        DateTime::from_timestamp(run.date, 0)
                            .map(|dt| dt.format("%d.%m.%Y %H:%M:%S").to_string())
                            .unwrap_or_else(|| format!("Ungültiger Zeitstempel ({})", run.date)),
                    ]);
                }

                let mut table = builder.build();

                table.with(Style::rounded());

                table.modify(Rows::first(), Color::BOLD);

                for (num, run) in list.generations.into_iter().rev().enumerate() {
                    match run.status {
                        GenerationStatus::Started => {}
                        GenerationStatus::Failed => {
                            table.modify((num + 1, 1), Color::FG_RED);
                        }
                        GenerationStatus::Unchanged => {
                            table.modify((num + 1, 1), Color::FG_BLUE);
                        }
                        GenerationStatus::Finished => {
                            table.modify((num + 1, 1), Color::FG_GREEN);
                        }
                    }
                }

                println!("{}", table);
            }
            DisplayOption::Json => {
                println!("{}", serde_json::to_string_pretty(&list).map_err(InfoError::SerializeJSON)?);
            }
            DisplayOption::Toml => {
                println!("{}", toml::to_string_pretty(&list).map_err(InfoError::SerializeTOML)?);
            }
        }

        Ok(())
    } else {
        eprintln!("Request-Fehler: Konnte Generations nicht extrahieren: {}", response.status());

        Err(InfoError::Extraction {
            status: response.status(),
        })
    }
}
