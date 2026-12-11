pub mod entries;
pub mod summary;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use axum::async_trait;
use axum::body::Bytes;
use axum::extract::{FromRequest, Request, State};
use axum::http::header;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;

use crate::error::AppError;
use crate::repository::Repository;

/// Source of "now". Injected so tests can fix the time.
pub type Clock = Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>;

#[derive(Clone)]
pub struct AppState {
    pub repository: Repository,
    pub clock: Clock,
    /// When set, every `/api/v1` request must send `Authorization: Bearer <key>`.
    pub api_key: Option<Arc<str>>,
}

impl AppState {
    pub fn new(repository: Repository) -> Self {
        AppState {
            repository,
            clock: Arc::new(Utc::now),
            api_key: None,
        }
    }

    pub fn now(&self) -> DateTime<Utc> {
        (self.clock)()
    }
}

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/entries", get(entries::list).post(entries::create))
        .route(
            "/entries/:id",
            get(entries::get_one)
                .put(entries::update)
                .delete(entries::remove),
        )
        .route("/summary", get(summary::summary))
        .route("/alerts", get(summary::alerts))
        .method_not_allowed_fallback(method_not_allowed)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_api_key,
        ))
        .with_state(state);
    Router::new()
        .route("/health", get(health))
        .nest("/api/v1", api)
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
}

/// Liveness check for hosting platforms. Needs no key and does not touch the database.
async fn health() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({ "status": "ok" }))
}

async fn require_api_key(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    if let Some(expected) = &state.api_key {
        let provided = request
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "));
        let accepted =
            provided.is_some_and(|key| constant_time_equal(key.as_bytes(), expected.as_bytes()));
        if !accepted {
            return Err(AppError::Unauthorized(
                "missing or invalid API key".to_string(),
            ));
        }
    }
    Ok(next.run(request).await)
}

/// Compares without stopping at the first difference, so timing does not reveal the key.
fn constant_time_equal(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0u8, |difference, (a, b)| difference | (a ^ b))
            == 0
}

async fn not_found() -> AppError {
    AppError::NotFound("route not found".to_string())
}

async fn method_not_allowed() -> AppError {
    AppError::MethodNotAllowed("method not allowed for this route".to_string())
}

/// Runs a blocking database call off the async runtime.
pub(crate) async fn blocking<T, F>(work: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| AppError::Internal(format!("blocking task failed: {error}")))?
}

/// JSON body extractor with API-format rejections:
/// wrong content type -> 415, text that is not JSON -> 400,
/// valid JSON that does not fit the type (wrong type, missing field) -> 422.
pub struct AppJson<T>(pub T);

fn is_json_content_type(request: &Request) -> bool {
    let Some(value) = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let media_type = value.split(';').next().unwrap_or("").trim().to_lowercase();
    media_type == "application/json"
        || (media_type.starts_with("application/") && media_type.ends_with("+json"))
}

#[async_trait]
impl<S, T> FromRequest<S> for AppJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Self, AppError> {
        if !is_json_content_type(&request) {
            return Err(AppError::UnsupportedMediaType(
                "content type must be application/json".to_string(),
            ));
        }
        let bytes = Bytes::from_request(request, state)
            .await
            .map_err(|rejection| AppError::BadRequest(rejection.body_text()))?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| AppError::BadRequest("request body is not valid JSON".to_string()))?;
        let parsed = serde_json::from_value(value)
            .map_err(|error| AppError::ValidationFailed(error.to_string()))?;
        Ok(AppJson(parsed))
    }
}
