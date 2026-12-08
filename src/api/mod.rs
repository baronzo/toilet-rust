pub mod entries;
pub mod summary;

use axum::Router;

use crate::error::AppError;

pub fn router() -> Router {
    let api = Router::new();
    Router::new().nest("/api/v1", api).fallback(not_found)
}

async fn not_found() -> AppError {
    AppError::NotFound("route not found".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn unknown_route_returns_json_not_found() {
        let response = router()
            .oneshot(Request::get("/nope").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), 404);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["error"]["code"], "not_found");
    }
}
