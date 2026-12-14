use crate::{dto::HealthResponse, server::AppState};
use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use std::time::Duration;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/health", get(health_check))
        .route("/health/db", get(database_check))
}

/// Liveness: the process is up. Never touches the database, because Fly calls it
/// every 15s and a query each time would keep Neon's compute from ever suspending
/// (burning the free plan's compute allowance).
#[utoipa::path(
    get,
    path = "/health",
    tag = "Health",
    responses((status = 200, description = "Service is up", body = HealthResponse)),
)]
pub async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "OK",
        database: "unchecked",
        timestamp: chrono::Utc::now().timestamp(),
    })
}

/// Database check: 200 when the database answers within 2s, otherwise 503.
/// For people and occasional monitors only; wakes Neon if it is suspended.
#[utoipa::path(
    get,
    path = "/health/db",
    tag = "Health",
    responses(
        (status = 200, description = "Database is up", body = HealthResponse),
        (status = 503, description = "Database unreachable", body = HealthResponse),
    ),
)]
pub async fn database_check(State(state): State<AppState>) -> (StatusCode, Json<HealthResponse>) {
    let db_up = tokio::time::timeout(
        Duration::from_secs(2),
        sqlx::query("SELECT 1").execute(state.db.as_ref()),
    )
    .await
    .is_ok_and(|r| r.is_ok());

    let (status, body_status, database) = if db_up {
        (StatusCode::OK, "OK", "up")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "UNAVAILABLE", "down")
    };
    (
        status,
        Json(HealthResponse {
            status: body_status,
            database,
            timestamp: chrono::Utc::now().timestamp(),
        }),
    )
}
