//! HTTP-level tests. The clock is fixed at 2026-12-08 12:00 +07:00 (05:00 UTC).

use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use chrono::{TimeZone, Utc};
use serde_json::{json, Value};
use tower::ServiceExt;

use super::{router, AppState};
use crate::repository::Repository;

fn app() -> Router {
    let mut state = AppState::new(Repository::open_in_memory().unwrap());
    let now = Utc.with_ymd_and_hms(2026, 12, 8, 5, 0, 0).unwrap();
    state.clock = Arc::new(move || now);
    router(state)
}

async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<&str>,
    content_type: Option<&str>,
) -> (u16, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(content_type) = content_type {
        builder = builder.header("content-type", content_type);
    }
    let request = builder
        .body(body.map_or_else(Body::empty, |text| Body::from(text.to_string())))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, value)
}

async fn get(app: &Router, uri: &str) -> (u16, Value) {
    send(app, "GET", uri, None, None).await
}

async fn post(app: &Router, body: Value) -> (u16, Value) {
    send(
        app,
        "POST",
        "/api/v1/entries",
        Some(&body.to_string()),
        Some("application/json"),
    )
    .await
}

async fn put(app: &Router, id: i64, body: Value) -> (u16, Value) {
    let uri = format!("/api/v1/entries/{id}");
    send(
        app,
        "PUT",
        &uri,
        Some(&body.to_string()),
        Some("application/json"),
    )
    .await
}

#[tokio::test]
async fn unknown_route_returns_json_not_found() {
    let (status, body) = get(&app(), "/nope").await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], "not_found");
}

// ---- T03: entries ----

#[tokio::test]
async fn quick_log_creates_an_entry_with_the_current_time() {
    let (status, body) = post(&app(), json!({"kind": "stool"})).await;
    assert_eq!(status, 201);
    assert_eq!(body["occurred_at"], "2026-12-08T12:00:00+07:00");
    assert_eq!(body["kind"], "stool");
    assert_eq!(body["bristol"], Value::Null);
    assert_eq!(body["symptoms"], json!([]));
    assert_eq!(body["note"], "");
    assert_eq!(body["created_at"], "2026-12-08T12:00:00+07:00");
    assert!(body["id"].is_i64());
}

#[tokio::test]
async fn times_in_other_offsets_are_returned_in_plus_seven() {
    let (_, body) = post(
        &app(),
        json!({"kind": "urine", "occurred_at": "2026-12-08T01:00:00Z"}),
    )
    .await;
    assert_eq!(body["occurred_at"], "2026-12-08T08:00:00+07:00");
}

#[tokio::test]
async fn list_uses_month_boundaries_in_plus_seven() {
    let app = app();
    post(
        &app,
        json!({"kind": "stool", "occurred_at": "2026-11-30T23:59:59+07:00"}),
    )
    .await;
    post(
        &app,
        json!({"kind": "stool", "occurred_at": "2026-12-01T00:00:00+07:00"}),
    )
    .await;
    let (status, body) = get(&app, "/api/v1/entries?month=2026-12").await;
    assert_eq!(status, 200);
    let entries = body["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["occurred_at"], "2026-12-01T00:00:00+07:00");
    // Default month is the current one.
    let (_, default_month) = get(&app, "/api/v1/entries").await;
    assert_eq!(default_month, body);
}

#[tokio::test]
async fn list_is_newest_first_with_id_as_tie_breaker() {
    let app = app();
    let (_, older) = post(
        &app,
        json!({"kind": "stool", "occurred_at": "2026-12-02T08:00:00+07:00"}),
    )
    .await;
    let (_, first) = post(
        &app,
        json!({"kind": "stool", "occurred_at": "2026-12-03T08:00:00+07:00"}),
    )
    .await;
    let (_, second) = post(
        &app,
        json!({"kind": "urine", "occurred_at": "2026-12-03T08:00:00+07:00"}),
    )
    .await;
    let (_, body) = get(&app, "/api/v1/entries?month=2026-12").await;
    let ids: Vec<&Value> = body["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["id"])
        .collect();
    assert_eq!(ids, [&second["id"], &first["id"], &older["id"]]);
}

#[tokio::test]
async fn empty_month_returns_an_empty_list() {
    let (status, body) = get(&app(), "/api/v1/entries?month=2026-01").await;
    assert_eq!(status, 200);
    assert_eq!(body, json!({"entries": []}));
}

#[tokio::test]
async fn invalid_month_is_a_bad_request() {
    for uri in [
        "/api/v1/entries?month=2026-13",
        "/api/v1/entries?month=abc",
        "/api/v1/entries?month=2027-01",
        "/api/v1/summary?month=2027-01",
        "/api/v1/summary?month=2026-13",
        "/api/v1/summary?month=abc",
    ] {
        let (status, body) = get(&app(), uri).await;
        assert_eq!(status, 400, "{uri}");
        assert_eq!(body["error"]["code"], "bad_request");
    }
}

#[tokio::test]
async fn unknown_id_returns_404_for_get_put_and_delete() {
    let app = app();
    assert_eq!(get(&app, "/api/v1/entries/99").await.0, 404);
    assert_eq!(
        put(
            &app,
            99,
            json!({"kind": "stool", "occurred_at": "2026-12-08T08:00:00+07:00"})
        )
        .await
        .0,
        404
    );
    assert_eq!(
        send(&app, "DELETE", "/api/v1/entries/99", None, None)
            .await
            .0,
        404
    );
}

#[tokio::test]
async fn non_numeric_id_is_a_bad_request() {
    assert_eq!(get(&app(), "/api/v1/entries/abc").await.0, 400);
}

#[tokio::test]
async fn malformed_json_is_400_and_wrong_content_type_is_415() {
    let app = app();
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/entries",
        Some("{not json"),
        Some("application/json"),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"]["code"], "bad_request");
    let (status, body) = send(
        &app,
        "POST",
        "/api/v1/entries",
        Some("{\"kind\":\"stool\"}"),
        Some("text/plain"),
    )
    .await;
    assert_eq!(status, 415);
    assert_eq!(body["error"]["code"], "unsupported_media_type");
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/entries",
        Some("{\"kind\":\"stool\"}"),
        None,
    )
    .await;
    assert_eq!(status, 415);
}

#[tokio::test]
async fn unsupported_method_returns_a_json_405() {
    let app = app();
    for (method, uri) in [
        ("PATCH", "/api/v1/entries/1"),
        ("DELETE", "/api/v1/entries"),
        ("POST", "/api/v1/summary"),
    ] {
        let (status, body) = send(&app, method, uri, None, None).await;
        assert_eq!(status, 405, "{method} {uri}");
        assert_eq!(body["error"]["code"], "method_not_allowed");
    }
}

#[tokio::test]
async fn invalid_content_returns_422() {
    let app = app();
    let cases = [
        json!({}),
        json!({"kind": "other"}),
        json!({"kind": null}),
        json!({"kind": 1}),
        json!({"kind": "Stool"}),
        json!({"kind": ""}),
        json!({"kind": "stool", "symptoms": ["itch"]}),
        json!({"kind": "stool", "occurred_at": "yesterday"}),
        json!({"kind": "stool", "bristol": 8}),
        json!({"kind": "stool", "bristol": 300}),
        json!({"kind": "urine", "bristol": 4}),
        json!({"kind": "stool", "symptoms": ["normal", "pain"]}),
        json!({"kind": "stool", "note": "x".repeat(501)}),
        json!({"kind": "stool", "occurred_at": "2026-12-08T12:00:01+07:00"}),
    ];
    for body in cases {
        let (status, response) = post(&app, body.clone()).await;
        assert_eq!(status, 422, "{body}");
        assert_eq!(response["error"]["code"], "validation_failed");
    }
}

#[tokio::test]
async fn put_requires_occurred_at() {
    let app = app();
    let (_, created) = post(&app, json!({"kind": "stool"})).await;
    let (status, body) = put(
        &app,
        created["id"].as_i64().unwrap(),
        json!({"kind": "stool"}),
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["message"], "occurred_at is required");
}

#[tokio::test]
async fn put_replaces_the_entry_and_clears_omitted_fields() {
    let app = app();
    let (_, created) = post(
        &app,
        json!({"kind": "stool", "bristol": 4, "symptoms": ["pain", "pain", "blood"], "note": "hi"}),
    )
    .await;
    assert_eq!(created["symptoms"], json!(["pain", "blood"]));
    let id = created["id"].as_i64().unwrap();
    let (status, updated) = put(
        &app,
        id,
        json!({"kind": "urine", "occurred_at": "2026-12-07T10:00:00+07:00"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(updated["kind"], "urine");
    assert_eq!(updated["bristol"], Value::Null);
    assert_eq!(updated["symptoms"], json!([]));
    assert_eq!(updated["note"], "");
    assert_eq!(updated["occurred_at"], "2026-12-07T10:00:00+07:00");
    assert_eq!(updated["created_at"], created["created_at"]);
    assert_eq!(get(&app, &format!("/api/v1/entries/{id}")).await.1, updated);
}

#[tokio::test]
async fn delete_returns_204_and_removes_the_entry() {
    let app = app();
    let (_, created) = post(&app, json!({"kind": "stool"})).await;
    let uri = format!("/api/v1/entries/{}", created["id"]);
    let (status, body) = send(&app, "DELETE", &uri, None, None).await;
    assert_eq!((status, body), (204, Value::Null));
    assert_eq!(get(&app, &uri).await.0, 404);
}

// ---- T04-T06: summary ----

#[tokio::test]
async fn summary_returns_totals_daily_comparison_and_time_of_day() {
    let app = app();
    post(
        &app,
        json!({"kind": "stool", "occurred_at": "2026-12-01T08:00:00+07:00"}),
    )
    .await;
    post(
        &app,
        json!({"kind": "urine", "occurred_at": "2026-12-02T00:30:00+07:00"}),
    )
    .await;
    post(
        &app,
        json!({"kind": "urine", "occurred_at": "2026-12-02T22:00:00+07:00"}),
    )
    .await;
    post(
        &app,
        json!({"kind": "stool", "occurred_at": "2026-11-08T23:59:59+07:00"}),
    )
    .await;
    post(
        &app,
        json!({"kind": "stool", "occurred_at": "2026-11-09T00:00:00+07:00"}),
    )
    .await;

    let (status, body) = get(&app, "/api/v1/summary").await;
    assert_eq!(status, 200);
    assert_eq!(body["month"], "2026-12");
    assert_eq!(
        (
            body["total"].clone(),
            body["stool"].clone(),
            body["urine"].clone()
        ),
        (json!(3), json!(1), json!(2))
    );
    assert_eq!(body["average_per_day"], 0.38); // 3 entries / 8 elapsed days
    assert_eq!(body["daily"].as_array().unwrap().len(), 31);
    assert_eq!(
        body["daily"][1],
        json!({"date": "2026-12-02", "stool": 0, "urine": 2})
    );
    assert_eq!(
        body["previous_period"],
        json!({"from": "2026-11-01", "to": "2026-11-08", "total": 1, "difference": 2})
    );
    assert_eq!(
        body["time_of_day"],
        json!({"morning": 1, "midday": 0, "evening": 0, "night": 2})
    );
}

#[tokio::test]
async fn summary_of_an_empty_month_is_zeros() {
    let (status, body) = get(&app(), "/api/v1/summary?month=2026-01").await;
    assert_eq!(status, 200);
    assert_eq!(body["total"], 0);
    assert_eq!(body["average_per_day"], 0.0);
    assert_eq!(body["previous_period"]["to"], "2025-12-31");
}

#[tokio::test]
async fn summary_of_a_future_month_is_a_bad_request() {
    let (status, body) = get(&app(), "/api/v1/summary?month=2027-01").await;
    assert_eq!(status, 400);
    assert_eq!(body["error"]["code"], "bad_request");
}

// ---- T07: alerts ----

#[tokio::test]
async fn alerts_are_empty_for_an_empty_database() {
    let (status, body) = get(&app(), "/api/v1/alerts").await;
    assert_eq!((status, body), (200, json!({"alerts": []})));
}

#[tokio::test]
async fn no_stool_alert_looks_across_months() {
    let app = app();
    post(
        &app,
        json!({"kind": "stool", "occurred_at": "2026-12-05T08:00:00+07:00"}),
    )
    .await;
    assert_eq!(get(&app, "/api/v1/alerts").await.1, json!({"alerts": []}));
    let app = self::app();
    post(
        &app,
        json!({"kind": "stool", "occurred_at": "2026-11-20T08:00:00+07:00"}),
    )
    .await;
    let (_, body) = get(&app, "/api/v1/alerts").await;
    assert_eq!(body["alerts"][0]["code"], "no_stool");
}

#[tokio::test]
async fn loose_stool_alert_needs_three_entries_today() {
    let app = app();
    for hour in [1, 2] {
        post(&app, json!({"kind": "stool", "bristol": 6, "occurred_at": format!("2026-12-08T0{hour}:00:00+07:00")})).await;
    }
    assert_eq!(get(&app, "/api/v1/alerts").await.1, json!({"alerts": []}));
    post(
        &app,
        json!({"kind": "stool", "bristol": 7, "occurred_at": "2026-12-08T03:00:00+07:00"}),
    )
    .await;
    let (_, body) = get(&app, "/api/v1/alerts").await;
    assert_eq!(body["alerts"][0]["code"], "loose_stool");
}

#[tokio::test]
async fn blood_alert_disappears_when_the_entry_is_edited_or_deleted() {
    let app = app();
    let (_, created) = post(
        &app,
        json!({"kind": "urine", "symptoms": ["blood"], "occurred_at": "2026-12-02T08:00:00+07:00"}),
    )
    .await;
    let id = created["id"].as_i64().unwrap();
    let (_, body) = get(&app, "/api/v1/alerts").await;
    assert_eq!(body["alerts"][0]["code"], "blood");
    assert_eq!(
        body["alerts"][0]["message"],
        "Blood was recorded. Please consider seeing a doctor."
    );

    put(
        &app,
        id,
        json!({"kind": "urine", "occurred_at": "2026-12-02T08:00:00+07:00"}),
    )
    .await;
    assert_eq!(get(&app, "/api/v1/alerts").await.1, json!({"alerts": []}));

    put(
        &app,
        id,
        json!({"kind": "urine", "symptoms": ["blood"], "occurred_at": "2026-12-02T08:00:00+07:00"}),
    )
    .await;
    assert_eq!(
        get(&app, "/api/v1/alerts").await.1["alerts"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    send(&app, "DELETE", &format!("/api/v1/entries/{id}"), None, None).await;
    assert_eq!(get(&app, "/api/v1/alerts").await.1, json!({"alerts": []}));
}

// ---- authentication and health ----

fn app_with_key() -> Router {
    let mut state = AppState::new(Repository::open_in_memory().unwrap());
    state.api_key = Some(Arc::from("secret-key"));
    router(state)
}

async fn get_with_authorization(app: &Router, uri: &str, value: Option<&str>) -> u16 {
    let mut builder = Request::builder().uri(uri);
    if let Some(value) = value {
        builder = builder.header("authorization", value);
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    response.status().as_u16()
}

#[tokio::test]
async fn api_key_is_required_when_configured() {
    let app = app_with_key();
    let uri = "/api/v1/entries";
    assert_eq!(get_with_authorization(&app, uri, None).await, 401);
    assert_eq!(
        get_with_authorization(&app, uri, Some("Bearer wrong")).await,
        401
    );
    assert_eq!(
        get_with_authorization(&app, uri, Some("secret-key")).await,
        401
    );
    assert_eq!(
        get_with_authorization(&app, uri, Some("Bearer secret-ke")).await,
        401
    );
    assert_eq!(
        get_with_authorization(&app, uri, Some("Bearer secret-key")).await,
        200
    );

    let (status, body) = get(&app, "/api/v1/alerts").await;
    assert_eq!(status, 401);
    assert_eq!(body["error"]["code"], "unauthorized");
}

#[tokio::test]
async fn health_needs_no_key() {
    let (status, body) = get(&app_with_key(), "/health").await;
    assert_eq!((status, body), (200, json!({"status": "ok"})));
}

// ---- CORS ----

fn app_with_cors() -> Router {
    let mut state = AppState::new(Repository::open_in_memory().unwrap());
    state.api_key = Some(Arc::from("secret-key"));
    state.allowed_origins =
        super::parse_allowed_origins("https://app.example.com, http://localhost:5173/").unwrap();
    router(state)
}

async fn headers_for(app: &Router, request: Request<Body>) -> (u16, axum::http::HeaderMap) {
    let response = app.clone().oneshot(request).await.unwrap();
    (response.status().as_u16(), response.headers().clone())
}

#[tokio::test]
async fn preflight_from_an_allowed_origin_succeeds_without_an_api_key() {
    let request = Request::builder()
        .method("OPTIONS")
        .uri("/api/v1/entries")
        .header("origin", "http://localhost:5173")
        .header("access-control-request-method", "POST")
        .header(
            "access-control-request-headers",
            "authorization,content-type",
        )
        .body(Body::empty())
        .unwrap();
    let (status, headers) = headers_for(&app_with_cors(), request).await;
    assert_eq!(status, 200);
    assert_eq!(
        headers["access-control-allow-origin"],
        "http://localhost:5173"
    );
    let allowed = headers["access-control-allow-headers"]
        .to_str()
        .unwrap()
        .to_lowercase();
    assert!(allowed.contains("authorization") && allowed.contains("content-type"));
    assert!(headers["access-control-allow-methods"]
        .to_str()
        .unwrap()
        .contains("DELETE"));
}

#[tokio::test]
async fn error_responses_carry_cors_headers_for_allowed_origins_only() {
    let app = app_with_cors();
    let call = |origin: &'static str| {
        Request::builder()
            .uri("/api/v1/entries")
            .header("origin", origin)
            .body(Body::empty())
            .unwrap()
    };
    let (status, headers) = headers_for(&app, call("https://app.example.com")).await;
    assert_eq!(status, 401);
    assert_eq!(
        headers["access-control-allow-origin"],
        "https://app.example.com"
    );

    let (status, headers) = headers_for(&app, call("https://evil.example.com")).await;
    assert_eq!(status, 401);
    assert!(!headers.contains_key("access-control-allow-origin"));
}

#[tokio::test]
async fn cors_is_off_by_default() {
    let request = Request::builder()
        .uri("/health")
        .header("origin", "https://app.example.com")
        .body(Body::empty())
        .unwrap();
    let (_, headers) = headers_for(&app(), request).await;
    assert!(!headers.contains_key("access-control-allow-origin"));
}

#[test]
fn origin_list_parsing() {
    let parsed =
        super::parse_allowed_origins(" https://a.example.com/ ,http://localhost:3000,").unwrap();
    assert_eq!(parsed, ["https://a.example.com", "http://localhost:3000"]);
    assert!(super::parse_allowed_origins("").unwrap().is_empty());
    for bad in [
        "*",
        "app.example.com",
        "https://a.example.com/path",
        "https://*.example.com",
        "https://",
    ] {
        assert!(super::parse_allowed_origins(bad).is_err(), "{bad}");
    }
}
