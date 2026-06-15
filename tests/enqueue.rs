use sagewai::{ArtifactDestination, EnqueueRequest, ExecutionMode, SagewaiClient};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn enqueue_run_posts_correct_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/workflows/enqueue"))
        .and(body_json(serde_json::json!({
            "workflow_name": "build-site",
            "input_data": {"brief": "..."},
            "execution_mode": "full",
            "security_profile_ref": "acme",
            "artifact_destination": {"type": "github", "target": "acme/site"}
        })))
        .respond_with(ResponseTemplate::new(202).set_body_json(serde_json::json!({
            "run_id": "abc123", "status": "pending"
        })))
        .mount(&server)
        .await;

    let client = SagewaiClient::new(&server.uri(), "test").unwrap();
    let resp = client.enqueue_run("build-site", &EnqueueRequest {
        input_data: Some(serde_json::json!({"brief": "..."})),
        execution_mode: ExecutionMode::Full,
        security_profile_ref: Some("acme".to_string()),
        security_overrides: None,
        artifact_destination: Some(ArtifactDestination {
            type_: "github".to_string(),
            target: Some("acme/site".to_string()),
            extra: None,
        }),
    }).await.unwrap();

    assert_eq!(resp.run_id, "abc123");
    assert_eq!(resp.status, "pending");
}

#[tokio::test]
async fn get_workflow_run_parses_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/workflows/runs/abc123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "workflow_name": "build-site",
            "run_id": "abc123",
            "status": "completed",
            "execution_mode": "full",
            "effective_secret_keys": ["ANTHROPIC_API_KEY", "GITHUB_TOKEN"]
        })))
        .mount(&server)
        .await;

    let client = SagewaiClient::new(&server.uri(), "test").unwrap();
    let run = client.get_workflow_run("abc123").await.unwrap();

    assert_eq!(run.status, "completed");
    assert_eq!(run.effective_secret_keys, vec!["ANTHROPIC_API_KEY", "GITHUB_TOKEN"]);
}
