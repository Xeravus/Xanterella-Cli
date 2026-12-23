use mockito::{Matcher, Server};
use serde_json::json;
use xanterella_core::{
    EventsFailed,
    git::{GitManager, GitServer, Pushed},
};

fn pushed() -> GitManager<Pushed> {
    GitManager {
        repo: String::new(),
        directory: String::new(),
        main_br: "staging".into(),
        state: Pushed,
    }
}

#[tokio::test]

async fn forgejo_creates_a_proposal_and_reports_rejections() {
    let mut server = Server::new_async().await;

    let provider = GitServer::Forgejo {
        api_url: format!("{}/api/v1/", server.url()),
        owner: "owner".into(),
        repo: "config".into(),
    };

    for status in [201, 403] {
        let request = server
            .mock("POST", "/api/v1/repos/owner/config/pulls")
            .match_header("authorization", "token fixture")
            .match_body(Matcher::PartialJson(json!({
                "head": "Xanterella/Generation-8", "base": "staging", "title": "Xanterella: Generation 8"
            })))
            .with_status(status)
            .with_body("fixture response")
            .create_async()
            .await;

        let result = pushed().pull_request(&provider, 8, "fixture").await;

        request.assert_async().await;

        if status == 201 {
            assert!(result.is_ok());
        } else {
            assert!(matches!(result, Err(EventsFailed::GitForgejoRequest(body)) if body == "fixture response"));
        }

        request.remove_async().await;
    }
}

#[tokio::test]

async fn gitlab_creates_a_proposal_and_reports_rejections() {
    let mut server = Server::new_async().await;

    let provider = GitServer::GitLab {
        api_url: format!("{}/api/v4/", server.url()),
        project_id: 42,
    };

    for status in [201, 403] {
        let request = server.mock("POST", "/api/v4/projects/42/merge_requests")
            .match_header("private-token", "fixture")
            .match_body(Matcher::PartialJson(json!({
                "source_branch": "Xanterella/Generation-8", "target_branch": "staging", "title": "Xanterella: Generation 8"
            })))
            .with_status(status).with_body("fixture response").create_async().await;

        let result = pushed().pull_request(&provider, 8, "fixture").await;

        request.assert_async().await;

        if status == 201 {
            assert!(result.is_ok());
        } else {
            assert!(matches!(result, Err(EventsFailed::GitLabRequest(body)) if body == "fixture response"));
        }

        request.remove_async().await;
    }
}
