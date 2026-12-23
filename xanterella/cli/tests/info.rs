use std::process::{Command, Output};

use mockito::Server;
use serde_json::{Value, json};

fn info(endpoint: &str, command: &str, format: &str, status: usize, body: Value) -> Output {
    let mut server = Server::new();

    let request = server
        .mock("GET", endpoint)
        .with_status(status)
        .with_header("content-type", "application/json")
        .with_body(body.to_string())
        .create();

    let output = Command::new(env!("CARGO_BIN_EXE_xanterella-cli"))
        .args(["info", "--url", &server.host_with_port(), format, command])
        .output()
        .unwrap();

    request.assert();

    output
}

#[test]

fn json_lists_use_the_server_field_names_and_preserve_values() {
    for (command, key, item) in [
        ("hosts", "hosts", json!({"hostname":"atlas","ip":"10.0.0.1","system":"x86_64-linux","remote_deploy":true})),
        ("profiles", "profiles", json!({"name":"desktop","dir":"apps"})),
        ("modules", "modules", json!({"name":"editor","desc":"Neovim"})),
        ("templates", "templates", json!({"name":"base","path":"flake.nix"})),
        ("raw-files", "raw", json!({"name":"icon","path":"icon.bin","readable":false})),
    ] {
        let expected = json!({ (key): [item] });

        let mut response = expected.clone();

        response["len"] = json!(1);

        response[key][0]["id"] = json!(42);

        let output = info(&format!("/{key}"), command, "json", 200, response);

        assert!(output.status.success(), "{command}: {:?}", output.stderr);

        assert_eq!(serde_json::from_slice::<Value>(&output.stdout).unwrap(), expected, "{command}");
    }
}

#[test]

fn empty_lists_remain_machine_readable_in_json_and_toml() {
    for (command, key) in [
        ("hosts", "hosts"),
        ("profiles", "profiles"),
        ("modules", "modules"),
        ("templates", "templates"),
        ("raw-files", "raw"),
    ] {
        let endpoint = format!("/{key}");

        let body = json!({"len":0, (key): []});

        let json_output = info(&endpoint, command, "json", 200, body.clone());

        assert!(json_output.status.success());

        assert_eq!(serde_json::from_slice::<Value>(&json_output.stdout).unwrap(), json!({(key): []}));

        let toml_output = info(&endpoint, command, "toml", 200, body);

        assert!(toml_output.status.success());

        let document: toml::Table = toml::from_str(std::str::from_utf8(&toml_output.stdout).unwrap()).unwrap();

        assert_eq!(document[key].as_array().unwrap().len(), 0, "{command}");
    }
}

#[test]

fn raw_tables_show_the_readability_column_and_value() {
    for format in ["simple", "default"] {
        let body = json!({"len":1,"raw":[{"name":"icon","path":"icon.bin","readable":false}]});

        let output = info("/raw", "raw-files", format, 200, body);

        assert!(output.status.success());

        let table = String::from_utf8(output.stdout).unwrap();

        for text in ["READABLE", "icon.bin", "False"] {
            assert!(table.contains(text), "{format}: {table}");
        }
    }
}

#[test]

fn invalid_response_reports_an_error_without_announcing_success() {
    let output = info("/raw", "raw-files", "json", 200, json!({"raws":[]}));

    assert_eq!(output.status.code(), Some(1));

    assert!(output.stdout.is_empty());

    let stderr = String::from_utf8(output.stderr).unwrap();

    assert!(!stderr.trim().is_empty());

    assert!(!stderr.contains("extracted"), "{stderr}");
}

#[test]

fn http_failure_returns_a_failing_exit_status() {
    let output = info("/raw", "raw-files", "json", 500, json!({}));

    assert!(output.stdout.is_empty());

    assert!(!output.stderr.is_empty());

    assert!(!output.status.success());
}
