// This is a simple example of an Axum web server that listens on port 3000.
// It serves the home page ("/") and a health check ("/health"), and logs every request.
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;
use tracing_subscriber::EnvFilter;

// Log filter used when RUST_LOG is not set.
const DEFAULT_LOG_FILTER: &str = "webserver=info,tower_http=info";

// Handles requests to the home page and returns a simple success status.
async fn index_handler() -> StatusCode {
    StatusCode::OK
}

// Liveness check: reports that the process is up and able to serve requests.
async fn health_handler() -> (StatusCode, Json<Value>) {
    (StatusCode::OK, Json(json!({ "status": "ok" })))
}

// Build the router with all routes and the request-logging layer.
fn app() -> Router {
    Router::new()
        .route("/", get(index_handler))
        .route("/health", get(health_handler))
        .layer(
            // TraceLayer logs at DEBUG by default; raise to INFO so requests show up
            // with the default filter. Logs method, path, status, and latency.
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
}

#[tokio::main]
async fn main() {
    // Set up logging; the level can be changed with the RUST_LOG environment variable.
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER)),
        )
        .init();

    // Open the server on port 3000 so it can accept incoming requests.
    let listener: TcpListener = TcpListener::bind("0.0.0.0:3000").await.unwrap();

    tracing::info!(addr = %listener.local_addr().unwrap(), "listening");

    // Start serving requests with Axum.
    axum::serve(listener, app()).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tower::ServiceExt;

    async fn get_request(uri: &str) -> axum::response::Response {
        app()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn health_returns_ok_json() {
        let response = get_request("/health").await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let value: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value, json!({ "status": "ok" }));
    }

    #[tokio::test]
    async fn index_still_returns_ok() {
        let response = get_request("/").await;
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn unknown_route_returns_404() {
        let response = get_request("/does-not-exist").await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
