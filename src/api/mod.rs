pub mod entries;
pub mod summary;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use axum::async_trait;
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, Request};
use axum::routing::get;
use axum::{Json, Router};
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
}

impl AppState {
    pub fn new(repository: Repository) -> Self {
        AppState {
            repository,
            clock: Arc::new(Utc::now),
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
        .with_state(state);
    Router::new().nest("/api/v1", api).fallback(not_found)
}

async fn not_found() -> AppError {
    AppError::NotFound("route not found".to_string())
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

/// `Json` with rejections converted to the API error format.
pub struct AppJson<T>(pub T);

#[async_trait]
impl<S, T> FromRequest<S> for AppJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Self, AppError> {
        let Json(value) = Json::<T>::from_request(request, state).await?;
        Ok(AppJson(value))
    }
}

impl From<JsonRejection> for AppError {
    fn from(rejection: JsonRejection) -> Self {
        match rejection {
            JsonRejection::JsonDataError(error) => AppError::ValidationFailed(error.body_text()),
            JsonRejection::JsonSyntaxError(_) => {
                AppError::BadRequest("request body is not valid JSON".to_string())
            }
            JsonRejection::MissingJsonContentType(_) => {
                AppError::UnsupportedMediaType("content type must be application/json".to_string())
            }
            other => AppError::BadRequest(other.body_text()),
        }
    }
}
