use crate::AppState;
use crate::server::create_app;
use crate::tests::common;
use crate::tests::fixtures::fixture;
use axum::{Router, body::Body, http::Request};
use http_body_util::BodyExt;
use reqwest::StatusCode;
use serde_json::Value;
use tower::ServiceExt;

const SERVER_ADDRESS: &str = "http://localhost:42010/apis/maloja_2";

async fn setup_test_router(state: &AppState) -> Router {
    let router = create_app(state).await;
    router.with_state(state.clone())
}

async fn get_json_response(app: Router, path: &str) -> Value {
    let url = format!("{}{}", SERVER_ADDRESS, path);
    let request = Request::get(url).body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let data: Value = serde_json::from_slice(&bytes).unwrap();
    data
}

#[tokio::test]
async fn get_artist_info() {
    let state = common().await;
    let app = setup_test_router(&state).await;

    fixture(1, 1, 1, 5, &state).await;

    let result = get_json_response(app, "/artist/1").await;
    assert!(result["name"].is_string());
}

#[tokio::test]
async fn get_album_info() {
    let state = common().await;
    let app = setup_test_router(&state).await;

    fixture(5, 5, 1, 5, &state).await;

    let result = get_json_response(app, "/album/1").await;
    assert!(result["album_title"].is_string());
}

#[tokio::test]
async fn get_track_info() {
    let state = common().await;
    let app = setup_test_router(&state).await;

    fixture(5, 1, 1, 5, &state).await;

    let result = get_json_response(app, "/track/1").await;
    assert!(result["title"].is_string());
}

#[tokio::test]
async fn get_scrobbles_all() {
    let state = common().await;
    let app = setup_test_router(&state).await;

    fixture(5, 5, 5, 3, &state).await;

    let result = get_json_response(app, "/scrobbles").await;
    assert_eq!(result["pagination"]["items_total"], 3);
}
