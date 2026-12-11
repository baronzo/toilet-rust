use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;
use thiserror::Error;

/// Single error type for the API. Every variant maps to one HTTP status and one error code.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    MethodNotAllowed(String),
    #[error("{0}")]
    UnsupportedMediaType(String),
    #[error("{0}")]
    ValidationFailed(String),
    /// The cause is logged and never returned to the client.
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
            AppError::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
            AppError::Unauthorized(_) => (StatusCode::UNAUTHORIZED, "unauthorized"),
            AppError::NotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
            AppError::MethodNotAllowed(_) => (StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed"),
            AppError::UnsupportedMediaType(_) => {
                (StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type")
            }
            AppError::ValidationFailed(_) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "validation_failed")
            }
            AppError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal_error"),
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        AppError::Internal(error.to_string())
    }
}

impl From<postgres::Error> for AppError {
    /// The top-level message is often generic ("error performing TLS handshake"), so the
    /// whole cause chain is included. It is logged, never returned to API clients.
    fn from(error: postgres::Error) -> Self {
        let mut message = error.to_string();
        let mut source = std::error::Error::source(&error);
        while let Some(cause) = source {
            message.push_str(&format!(": {cause}"));
            source = cause.source();
        }
        AppError::Internal(message)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        let message = match &self {
            AppError::Internal(cause) => {
                eprintln!("internal error: {cause}");
                "internal server error".to_string()
            }
            other => other.to_string(),
        };
        let body = Json(json!({ "error": { "code": code, "message": message } }));
        (status, body).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn render(error: AppError) -> (StatusCode, serde_json::Value) {
        let response = error.into_response();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn each_variant_maps_to_status_and_code() {
        let cases = [
            (AppError::BadRequest("m".into()), 400, "bad_request"),
            (AppError::Unauthorized("m".into()), 401, "unauthorized"),
            (AppError::NotFound("m".into()), 404, "not_found"),
            (
                AppError::MethodNotAllowed("m".into()),
                405,
                "method_not_allowed",
            ),
            (
                AppError::UnsupportedMediaType("m".into()),
                415,
                "unsupported_media_type",
            ),
            (
                AppError::ValidationFailed("m".into()),
                422,
                "validation_failed",
            ),
            (AppError::Internal("m".into()), 500, "internal_error"),
        ];
        for (error, expected_status, expected_code) in cases {
            let (status, body) = render(error).await;
            assert_eq!(status.as_u16(), expected_status);
            assert_eq!(body["error"]["code"], expected_code);
        }
    }

    #[tokio::test]
    async fn client_errors_return_their_message() {
        let error = AppError::ValidationFailed("bristol is only allowed for stool".into());
        let (_, body) = render(error).await;
        assert_eq!(
            body["error"]["message"],
            "bristol is only allowed for stool"
        );
    }

    #[tokio::test]
    async fn internal_error_hides_the_cause() {
        let (_, body) = render(AppError::Internal("no such table: entries".into())).await;
        assert!(!body.to_string().contains("no such table"));
        assert_eq!(body["error"]["message"], "internal server error");
    }
}
