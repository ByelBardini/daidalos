//! Borda HTTP do `/health`.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use daidalos_api::health::{HealthResponse, HealthStatus};

use super::service;
use crate::app::AppState;

pub(super) async fn get_health(
    State(state): State<AppState>,
) -> (StatusCode, Json<HealthResponse>) {
    let response = service::check(&state.pool).await;
    (status_code(response.status), Json(response))
}

const fn status_code(status: HealthStatus) -> StatusCode {
    match status {
        HealthStatus::Ok => StatusCode::OK,
        HealthStatus::Degraded => StatusCode::SERVICE_UNAVAILABLE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degraded_health_is_503() {
        assert_eq!(
            status_code(HealthStatus::Degraded),
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[test]
    fn ok_health_is_200() {
        assert_eq!(status_code(HealthStatus::Ok), StatusCode::OK);
    }
}
