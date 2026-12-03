use reqwest::Client;
use serde_json::json;
use xanterella_core::config::{AppSettings, NixChecking};

use crate::get_url;
#[allow(clippy::result_unit_err)]
pub async fn settings_nixchecking(
    url: Option<&str>, _check_true: &bool, check_false: &bool, pause_for: Option<&i8>, list: &bool,
) -> Result<(), ()> {
    let client = Client::new();
    let base_url = format!("http://{}/settings/nixchecking", get_url(url).await);
    if *list {
        let response = client.get(base_url).send().await.expect("Fehler beim senden der Request");
        let response = response.error_for_status().expect("Fehler beim empfangen der Response");
        let setting = response.json::<AppSettings>().await.expect("Fehler beim deserializieren der Response");

        match setting.nixchecking {
            NixChecking::True => println!("Flake-Check active"),
            NixChecking::False => println!("Flake-Check deactive"),
            NixChecking::PauseFor(runs) => println!("Flake-Check paused for {} runs", runs),
        }
    } else {
        let setting = if *check_false {
            NixChecking::False
        } else if let Some(runs) = pause_for {
            NixChecking::PauseFor(*runs)
        } else {
            NixChecking::True
        };

        let payload = json!({
            "nixchecking": setting
        });

        client.post(base_url).json(&payload).send().await.expect("Fehler beim senden der Request");
    }
    Ok(())
}
