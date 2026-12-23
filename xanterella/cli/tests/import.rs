#[path = "../../tests/support/flake.rs"]
mod flake;
#[path = "../../tests/support/mod.rs"]
mod support;

use mockito::{Matcher, Server};
use serde_json::json;
use xanterella_cli::execute::execute_extract;

#[tokio::test]

async fn imports_each_resource_from_a_real_flake() {
    let dir = support::TestDir::new();

    flake::write_flake(dir.path());

    let path = dir.path().to_str().unwrap();

    execute_extract(Some(path)).await.unwrap();

    let mut server = Server::new_async().await;

    let mut expected = Vec::new();

    for (endpoint, fields) in [
        ("/hosts/create", json!({"hostname":"worker","remote_deploy":true})),
        ("/profiles/create", json!({"name":"worker","dir":"apps"})),
        ("/modules/create", json!({"name":"editor","category":"tools"})),
        ("/packages/create", json!({"name":"nixpkgs","url":"github:NixOS/nixpkgs","flake":true})),
        ("/templates/create", json!({"path":"flake.nix"})),
        ("/templates/create", json!({"path":"flake-modules/packages.nix"})),
        ("/raw/create", json!({"name":"icon.bin","path":"icon.bin","content":[255,0,1],"readable":false})),
    ] {
        expected.push(server.mock("POST", endpoint).match_body(Matcher::PartialJson(fields)).create_async().await);
    }

    let config_dir = support::TestDir::new();

    let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_xanterella-cli"))
        .args(["add", "--flake", path, "--url", &server.host_with_port(), "--all"])
        .env("XANTERELLA_CONFIG", config_dir.path().join("cli.toml"))
        .output()
        .await
        .unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));

    for request in expected {
        request.assert_async().await;
    }
}

#[tokio::test]

async fn import_uses_config_when_flake_and_url_are_omitted() {
    use xanterella_core::config::{AppConfig, AppPaths};

    let dir = support::TestDir::new();

    flake::write_flake(dir.path());

    let mut server = Server::new_async().await;

    let request = server
        .mock("POST", "/hosts/create")
        .match_body(Matcher::PartialJson(json!({"hostname": "worker"})))
        .create_async()
        .await;

    let address: std::net::SocketAddr = server.host_with_port().parse().unwrap();

    let paths = AppPaths {
        config_file: dir.path().join("config.toml"),
        template_dir: None,
        database_url: String::new(),
    };

    AppConfig {
        import_directory: dir.path().display().to_string(),
        server_ip: address.ip().to_string(),
        port: address.port().into(),
        ..AppConfig::default()
    }
    .save(&paths)
    .unwrap();

    let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_xanterella-cli"))
        .args(["add", "--hosts"])
        .env("XANTERELLA_CONFIG", &paths.config_file)
        .env("XANTERELLA_DB", dir.path().join("unused.db"))
        .output()
        .await
        .unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));

    request.assert_async().await;
}
