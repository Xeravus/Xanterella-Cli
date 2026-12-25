#[path = "../../../tests/support/flake.rs"]
mod flake;
#[path = "../../../tests/support/mod.rs"]
mod support;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{app::create_app, test_helper::tests_utils::test_state};

async fn request(router: &Router, method: Method, path: &str, payload: Option<Value>, status: StatusCode) -> Value {
    let mut request = Request::builder().method(method).uri(path);

    let body = match payload {
        Some(value) => {
            request = request.header("content-type", "application/json");

            Body::from(value.to_string())
        }
        None => Body::empty(),
    };

    let response = router.clone().oneshot(request.body(body).unwrap()).await.unwrap();

    assert_eq!(response.status(), status, "{path}");

    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();

    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn extracts_flake_into_sqlite_and_clears_all_resources() {
    let dir = support::TestDir::new();

    flake::write_flake(dir.path());

    let state = test_state().await;

    state.config.write().await.config_directory = dir.path().display().to_string();

    let router = create_app(state);

    let result = request(&router, Method::GET, "/extract", None, StatusCode::OK).await;

    assert_eq!(result["status"], "success");

    for (path, key, value) in [
        ("/hosts/worker", "system", "x86_64-linux"),
        ("/profiles/worker", "dir", "apps"),
        ("/modules/editor", "category", "tools"),
        ("/packages/nixpkgs", "url", "github:NixOS/nixpkgs"),
        ("/templates/packages.nix", "path", "flake-modules/packages.nix"),
    ] {
        assert_eq!(request(&router, Method::GET, path, None, StatusCode::OK).await[key], value);
    }

    let result = request(&router, Method::GET, "/clear", None, StatusCode::OK).await;

    assert_eq!(result["message"], json!({"Hosts":1,"Modules":1,"Templates":2,"Profiles":1,"Raw":0,"Packages":1}));

    for path in ["/hosts", "/modules", "/profiles", "/templates", "/packages"] {
        assert_eq!(request(&router, Method::GET, path, None, StatusCode::OK).await["len"], 0);
    }
}

#[tokio::test]
async fn raw_files_round_trip_preserves_bytes_and_masks_binary_list_content() {
    let router = create_app(test_state().await);

    let payload = json!({"name":"icon","path":"images/icon.bin","readable":false,"content":[255,0,1]});

    request(&router, Method::POST, "/raw/create", Some(payload.clone()), StatusCode::OK).await;

    let item = request(&router, Method::GET, "/raw/icon", None, StatusCode::OK).await;

    assert_eq!(item["content"], payload["content"]);

    assert_eq!(item["path"], payload["path"]);

    let list = request(&router, Method::GET, "/raw", None, StatusCode::OK).await;

    assert_eq!(list["len"], 1);

    assert_eq!(list["raw"][0]["content"], " --- Cryptic Text --- ");

    request(&router, Method::DELETE, "/raw/icon", None, StatusCode::OK).await;

    for method in [Method::GET, Method::DELETE] {
        let error = request(&router, method, "/raw/icon", None, StatusCode::NOT_FOUND).await;

        assert_eq!(error["error"], "Data not found");
    }
}

#[tokio::test]
async fn templates_round_trip_through_router_and_database() {
    let router = create_app(test_state().await);

    let payload = json!({"name":"packages","path":"flake-modules/packages.nix","config":[]});

    request(&router, Method::POST, "/templates/create", Some(payload.clone()), StatusCode::OK).await;

    let list = request(&router, Method::GET, "/templates", None, StatusCode::OK).await;

    assert_eq!(list["len"], 1);

    assert_eq!(list["templates"][0]["path"], payload["path"]);

    assert_eq!(list["templates"][0]["config"], "");

    request(&router, Method::DELETE, "/templates/packages", None, StatusCode::OK).await;

    for method in [Method::GET, Method::DELETE] {
        request(&router, method, "/templates/packages", None, StatusCode::NOT_FOUND).await;
    }
}

#[tokio::test]
async fn nix_check_settings_round_trip_through_the_router() {
    let router = create_app(test_state().await);

    let path = "/settings?setting=flake-check";

    assert_eq!(request(&router, Method::GET, path, None, StatusCode::OK).await, json!({"flake-check":"True"}));

    for mode in [json!("False"), json!({"PauseFor":1}), json!({"PauseFor":255}), json!("True")] {
        let value = json!({"flake-check": mode});

        request(&router, Method::POST, "/settings", Some(json!({"setting":value})), StatusCode::OK).await;

        assert_eq!(request(&router, Method::GET, path, None, StatusCode::OK).await, value);
    }
}

#[tokio::test]
async fn zero_pause_is_rejected_without_changing_the_previous_setting() {
    let router = create_app(test_state().await);

    let value = json!({"flake-check":{"PauseFor":2}});

    request(&router, Method::POST, "/settings", Some(json!({"setting": value})), StatusCode::OK).await;

    let invalid = json!({"setting":{"flake-check":{"PauseFor":0}}});

    request(&router, Method::POST, "/settings", Some(invalid), StatusCode::BAD_REQUEST).await;

    assert_eq!(request(&router, Method::GET, "/settings?setting=flake-check", None, StatusCode::OK).await, value);
}

#[tokio::test]
async fn git_provider_is_read_only() {
    let router = create_app(test_state().await);

    let path = "/settings?setting=git-provider";

    let original = request(&router, Method::GET, path, None, StatusCode::OK).await;

    assert_eq!(original, json!({"git-provider":"github"}));

    let change = json!({"setting":{"git-provider":{"gitlab":{"api_url":"https://example.invalid", "project_id":42}}}});

    request(&router, Method::POST, "/settings", Some(change), StatusCode::NOT_FOUND).await;

    assert_eq!(request(&router, Method::GET, path, None, StatusCode::OK).await, original);
}

#[tokio::test]
async fn template_editor_preserves_source_on_conflicts_and_parse_errors() {
    let router = create_app(test_state().await);

    let path = "/templates/editor/source";

    let template = json!({"name":"editor","path":"editor.nix","config":[{"Bool":true}]});

    request(&router, Method::POST, "/templates/create", Some(template), StatusCode::OK).await;

    let original = request(&router, Method::GET, path, None, StatusCode::OK).await;

    assert_eq!(original["source"].as_str().unwrap().trim(), "true");

    let edit = json!({"source":"false","hash":original["hash"]});

    let saved = request(&router, Method::PUT, path, Some(edit.clone()), StatusCode::OK).await;

    assert_ne!(saved["hash"], original["hash"]);

    request(&router, Method::PUT, path, Some(edit), StatusCode::CONFLICT).await;

    let empty = json!({"source":"","hash":saved["hash"]});

    request(&router, Method::PUT, path, Some(empty), StatusCode::UNPROCESSABLE_ENTITY).await;

    let current = request(&router, Method::GET, path, None, StatusCode::OK).await;

    assert_eq!(current["source"].as_str().unwrap().trim(), "false");

    assert_eq!(current["hash"], saved["hash"]);

    let next = json!({"source":"true","hash":saved["hash"]});

    request(&router, Method::PUT, path, Some(next), StatusCode::OK).await;
}

#[tokio::test]
async fn inventory_editor_round_trips_each_source_field() {
    let dir = support::TestDir::new();

    flake::write_flake(dir.path());

    let state = test_state().await;

    state.config.write().await.config_directory = dir.path().display().to_string();

    let router = create_app(state);

    request(&router, Method::GET, "/extract", None, StatusCode::OK).await;

    for (i, path) in [
        "/hosts/worker/source/config",
        "/hosts/worker/source/hardware",
        "/hosts/worker/source/imports",
        "/hosts/worker/source/options",
        "/hosts/worker/source/profiles",
        "/modules/editor/source/config",
        "/modules/editor/source/options",
        "/profiles/worker/source/options",
        "/packages/nixpkgs/source",
    ]
    .iter()
    .enumerate()
    {
        let initial = request(&router, Method::GET, path, None, StatusCode::OK).await;

        let key = format!("input{i}");

        let draft = format!("{{ {key}.follows = \"nixpkgs\"; }}");

        let body = json!({"source": draft, "hash": initial["hash"]});

        let saved = request(&router, Method::PUT, path, Some(body.clone()), StatusCode::OK).await;

        let current = request(&router, Method::GET, path, None, StatusCode::OK).await;

        assert!(current["source"].as_str().unwrap().contains(&key), "{path}");

        assert_eq!(current["hash"], saved["hash"]);

        request(&router, Method::PUT, path, Some(body), StatusCode::CONFLICT).await;
    }
}

#[tokio::test]
async fn inventory_imports_detect_new_unchanged_and_modified_entries() {
    let router = create_app(test_state().await);
    let cases = [
        (
            "hosts",
            json!({
                "hostname":"example", "ip":"127.0.0.1", "system":"x86_64-linux", "remote_deploy":false,
                "profiles":[], "hardware":[], "options":[], "config":[], "imports":[]
            }),
            "ip",
            json!("192.0.2.1"),
        ),
        (
            "modules",
            json!({"name":"example","category":"tools","desc":"test","options":[],"config":[]}),
            "config",
            json!([{"Bool":true}]),
        ),
        ("profiles", json!({"name":"example","dir":"base","options":[]}), "options", json!([{"Bool":false}])),
        ("templates", json!({"name":"example","path":"example.nix","config":[]}), "config", json!([{"AttrSet":{}}])),
        ("packages", json!({"name":"example","url":"path:./local","flake":true,"follows":[]}), "flake", json!(false)),
        (
            "raw",
            json!({"name":"example","path":"notes.txt","content":[65],"readable":true}),
            "content",
            json!([66, 67]),
        ),
    ];

    for (kind, mut payload, field, replacement) in cases {
        let hash_path = format!("/{kind}/hash");
        let update = format!("/{kind}/update");
        let item = format!("/{kind}/example");
        let probe = json!({"name":"example","hash":"unknown"});
        let outcome = request(&router, Method::POST, &hash_path, Some(probe), StatusCode::OK).await;
        assert_eq!(outcome, "Created", "{kind}");

        request(&router, Method::POST, &update, Some(payload.clone()), StatusCode::OK).await;
        let original = request(&router, Method::GET, &item, None, StatusCode::OK).await;
        let original_hash = json!({"name":"example","hash":original["hash"]});
        let outcome = request(&router, Method::POST, &hash_path, Some(original_hash.clone()), StatusCode::OK).await;
        assert_eq!(outcome, "Unchanged", "{kind}");
        request(&router, Method::POST, &update, Some(payload.clone()), StatusCode::OK).await;
        assert_eq!(request(&router, Method::GET, &item, None, StatusCode::OK).await, original);

        payload[field] = replacement.clone();
        request(&router, Method::POST, &update, Some(payload), StatusCode::OK).await;
        let edited = request(&router, Method::GET, &item, None, StatusCode::OK).await;
        assert_eq!(edited[field], replacement, "{kind}");
        assert_eq!(edited["id"], original["id"]);
        assert_ne!(edited["hash"], original["hash"]);
        let outcome = request(&router, Method::POST, &hash_path, Some(original_hash), StatusCode::OK).await;
        assert_eq!(outcome, "Updated", "{kind}");
        request(&router, Method::DELETE, &item, None, StatusCode::OK).await;
        request(&router, Method::GET, &item, None, StatusCode::NOT_FOUND).await;
    }
}

#[tokio::test]
async fn generation_history_shows_latest_run_first_and_tracks_status_changes() {
    let router = create_app(test_state().await);
    let history = "/generations/list";
    let empty = request(&router, Method::GET, history, None, StatusCode::OK).await;
    assert_eq!(empty["generations"], json!([]));
    request(&router, Method::GET, "/generations/1", None, StatusCode::NOT_FOUND).await;
    for status in ["Finished", "Failed", "Unchanged"] {
        request(&router, Method::GET, "/generations", None, StatusCode::OK).await;
        let list = request(&router, Method::GET, history, None, StatusCode::OK).await;
        let latest = &list["generations"][0];
        assert_eq!(latest["status"], "Started");
        let id = latest["id"].as_i64().unwrap();
        let body = json!({"id":id,"status":status});
        let result = request(&router, Method::POST, "/generations", Some(body), StatusCode::OK).await;
        assert_eq!(result["new_status"], status);
        let run = request(&router, Method::GET, &format!("/generations/{id}"), None, StatusCode::OK).await;
        assert_eq!(run["status"], status);
        assert_eq!(run["date"], latest["date"]);
    }
    let list = request(&router, Method::GET, history, None, StatusCode::OK).await;
    assert_eq!(list["len"], 3);
    assert_eq!(list["generations"][0]["status"], "Unchanged");
    assert_eq!(list["generations"][2]["status"], "Finished");
}

#[tokio::test]
async fn package_editor_rejects_non_attribute_sets_without_changing_the_revision() {
    let router = create_app(test_state().await);
    let package = json!({"name":"tools","url":"path:./tools","flake":true,"follows":[]});
    request(&router, Method::POST, "/packages/create", Some(package), StatusCode::OK).await;
    let path = "/packages/tools/source";
    let original = request(&router, Method::GET, path, None, StatusCode::OK).await;
    for source in ["true", "[]", "\"nixpkgs\""] {
        let body = json!({"source":source,"hash":original["hash"]});
        let error = request(&router, Method::PUT, path, Some(body), StatusCode::UNPROCESSABLE_ENTITY).await;
        assert!(error["error"].as_str().unwrap().contains("Attributset"));
        assert_eq!(request(&router, Method::GET, path, None, StatusCode::OK).await, original);
    }
    let body = json!({"source":"{}","hash":original["hash"]});
    request(&router, Method::PUT, path, Some(body), StatusCode::OK).await;
}
