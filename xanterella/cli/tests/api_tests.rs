use mockito::{Matcher::Json, Server};
use serde_json::json;
use xanterella_cli::server::requests::{
    request_check, request_clear, request_deployment, request_generate, request_wipe,
};

#[tokio::test]

async fn test_request_clear_success() {
    let mut server = Server::new_async().await;

    let mock = server.mock("GET", "/clear").with_status(200).create_async().await;

    let url = server.host_with_port();

    let result = request_clear(Some(&url)).await;

    mock.assert_async().await;

    assert!(result.is_ok());
}

#[tokio::test]

async fn test_request_clear_failed() {
    let mut server = Server::new_async().await;

    let mock = server.mock("GET", "/clear").with_status(500).create_async().await;

    let url = server.host_with_port();

    let result = request_clear(Some(&url)).await;

    mock.assert_async().await;

    assert!(result.is_err());
}

#[tokio::test]

async fn test_request_generate_success() {
    let mut server = Server::new_async().await;

    let mock = server.mock("GET", "/generate").with_status(200).create_async().await;

    let url = server.host_with_port();

    let result = request_generate(Some(&url)).await;

    mock.assert_async().await;

    assert!(result.is_ok());
}

#[tokio::test]

async fn test_request_generate_failed() {
    let mut server = Server::new_async().await;

    let mock = server.mock("GET", "/generate").with_status(500).create_async().await;

    let url = server.host_with_port();

    let result = request_generate(Some(&url)).await;

    mock.assert_async().await;

    assert!(result.is_err());
}

#[tokio::test]

async fn test_request_wipe_success() {
    let mut server = Server::new_async().await;

    let mock = server.mock("GET", "/wipe").with_status(200).create_async().await;

    let url = server.host_with_port();

    let result = request_wipe(Some(&url)).await;

    mock.assert_async().await;

    assert!(result.is_ok());
}

#[tokio::test]

async fn test_request_wipe_failed() {
    let mut server = Server::new_async().await;

    let mock = server.mock("GET", "/wipe").with_status(500).create_async().await;

    let url = server.host_with_port();

    let result = request_wipe(Some(&url)).await;

    mock.assert_async().await;

    assert!(result.is_err());
}

#[tokio::test]

async fn test_request_check_success() {
    let mut server = Server::new_async().await;

    let mock = server.mock("GET", "/config/check").with_status(200).create_async().await;

    let url = server.host_with_port();

    let result = request_check(Some(&url)).await;

    mock.assert_async().await;

    assert!(result.is_ok());
}

#[tokio::test]

async fn test_request_check_failed() {
    let mut server = Server::new_async().await;

    let mock = server.mock("GET", "/config/check").with_status(500).create_async().await;

    let url = server.host_with_port();

    let result = request_check(Some(&url)).await;

    mock.assert_async().await;

    assert!(result.is_err());
}

#[tokio::test]

async fn test_request_deployment_success() {
    let mut server = Server::new_async().await;

    let mock = server
        .mock("POST", "/deploy")
        .match_body(Json(json!({
            "hosts": ["hosts"]
        })))
        .with_status(200)
        .create_async()
        .await;

    let url = server.host_with_port();

    let result = request_deployment(Some(&url), &["hosts"]).await;

    mock.assert_async().await;

    assert!(result.is_ok());
}

#[tokio::test]

async fn test_request_deployment_failed() {
    let mut server = Server::new_async().await;

    let mock = server
        .mock("POST", "/deploy")
        .match_body(Json(json!({
            "hosts": ["hosts"]
        })))
        .with_status(500)
        .create_async()
        .await;

    let url = server.host_with_port();

    let result = request_deployment(Some(&url), &["hosts"]).await;

    mock.assert_async().await;

    assert!(result.is_err());
}

#[tokio::test]

async fn test_request_deployment_success_all() {
    let mut server = Server::new_async().await;

    let mock = server.mock("GET", "/deploy").with_status(200).create_async().await;

    let url = server.host_with_port();

    let result = request_deployment::<&str>(Some(&url), &[]).await;

    mock.assert_async().await;

    assert!(result.is_ok());
}

#[tokio::test]

async fn test_request_deployment_failed_all() {
    let mut server = Server::new_async().await;

    let mock = server.mock("GET", "/deploy").with_status(500).create_async().await;

    let url = server.host_with_port();

    let result = request_deployment::<&str>(Some(&url), &[]).await;

    mock.assert_async().await;

    assert!(result.is_err());
}

#[tokio::test]

async fn cli_pause_accepts_full_u8_range_and_rejects_zero() {
    let mut server = Server::new_async().await;

    let request = server
        .mock("POST", "/settings")
        .match_body(Json(json!({"setting":{"flake-check":{"PauseFor":255}}})))
        .create_async()
        .await;

    for runs in ["255", "0", "256"] {
        let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_xanterella-cli"))
            .args([
                "settings",
                "--url",
                &server.host_with_port(),
                "change",
                "flake-check",
                "pause",
                runs,
            ])
            .output()
            .await
            .unwrap();

        assert_eq!(
            output.status.code(),
            Some(if runs == "255" { 0 } else { 2 }),
            "pause {runs}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    request.assert_async().await;
}
