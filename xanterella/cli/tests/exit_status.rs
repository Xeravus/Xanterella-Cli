use std::process::{Command, Output};

use mockito::{Matcher, Server};
use serde_json::json;

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xanterella-cli")).args(args).output().unwrap()
}

fn assert_failure(output: &Output, args: &[&str]) {
    assert_eq!(output.status.code(), Some(1), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
    assert!(!output.stderr.is_empty(), "{args:?} should report its error");
}

#[test]
fn http_errors_reach_main_for_server_commands() {
    let mut server = Server::new();
    let address = server.host_with_port();
    let cases: &[(&str, &str, &[&str])] = &[
        ("GET", "/clear", &["clear", "--url", &address]),
        ("GET", "/generate", &["generate", "--url", &address]),
        ("GET", "/wipe", &["wipe", "--url", &address]),
        ("GET", "/config/check", &["check", "--url", &address]),
        ("GET", "/deploy", &["deploy", "--url", &address]),
        ("POST", "/deploy", &["deploy", "--url", &address, "atlas"]),
        ("GET", "/generations/list", &["generations", &address, "show"]),
    ];
    for &(method, path, args) in cases {
        let request = server.mock(method, path).with_status(503).create();
        let output = cli(args);
        request.assert();
        assert_failure(&output, args);
    }
}

#[test]
fn settings_show_propagates_decode_errors_and_change_propagates_http_errors() {
    let mut server = Server::new();
    let address = server.host_with_port();
    for setting in ["flake-check", "git-provider"] {
        let request = server
            .mock("GET", "/settings")
            .match_query(Matcher::UrlEncoded("setting".into(), setting.into()))
            .with_body("{}")
            .create();
        let args = ["settings", "--url", &address, "show", setting];
        let output = cli(&args);
        request.assert();
        assert_failure(&output, &args);
        assert!(output.stdout.is_empty());
    }
    for action in [&["enable"][..], &["disable"], &["pause", "2"]] {
        let request = server.mock("POST", "/settings").with_status(400).create();
        let mut args = vec!["settings", "--url", &address, "change", "flake-check"];
        args.extend_from_slice(action);
        let output = cli(&args);
        request.assert();
        assert_failure(&output, &args);
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn generations_show_returns_success_only_for_decodable_data() {
    let mut server = Server::new();
    let address = server.host_with_port();
    let args = ["generations", &address, "show", "json"];
    let rows = json!([{"id":7,"date":100,"status":"Finished"}]);
    let response = json!({"len":1,"generations":rows});
    let valid = server.mock("GET", "/generations/list").with_body(response.to_string()).create();
    let output = cli(&args);
    valid.assert();
    assert!(output.status.success());
    let document: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["generations"], rows);
    valid.remove();

    let invalid = server.mock("GET", "/generations/list").with_body("{}").create();
    let output = cli(&args);
    invalid.assert();
    assert_failure(&output, &args);
    assert!(output.stdout.is_empty());
}

#[test]
fn unavailable_ping_executable_returns_failure() {
    let status = Command::new(env!("CARGO_BIN_EXE_xanterella-cli"))
        .env("PATH", "/dev/null")
        .args(["ping", "127.0.0.1"])
        .output()
        .unwrap()
        .status;
    assert_eq!(status.code(), Some(1));
}
