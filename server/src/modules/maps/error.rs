//! Erro dos mapas: cada variante cita o id e a forma esperada, e a resposta
//! leva o `LibraryErrorBody` do `daidalos-api`.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use daidalos_api::library::{LibraryErrorBody, LibraryErrorCode};
use uuid::Uuid;

use super::repository::MapRepositoryError;

/// Falha de uma rota de `/maps`.
///
/// # Examples
///
/// ```
/// use axum::http::StatusCode;
/// use axum::response::IntoResponse;
/// use daidalos_server::modules::maps::MapsError;
///
/// let error = MapsError::DocVersionConflict { map: uuid::Uuid::nil(), current: 3, got: 2 };
/// assert!(error.to_string().contains("got 2"));
/// assert_eq!(error.into_response().status(), StatusCode::CONFLICT);
/// ```
#[derive(Debug, thiserror::Error)]
pub enum MapsError {
    /// Corpo ou query que não é o pedido esperado.
    #[error("maps request must be {expected}, got: {reason}")]
    InvalidBody {
        /// A forma esperada.
        expected: &'static str,
        /// O que o extrator ou a validação recusou.
        reason: String,
    },
    /// Mapa, pasta ou tag que não é viva do dono — inclusive a de outro dono.
    #[error("{kind} {id:?} must be a live {kind} of the session owner, got none")]
    NotFound {
        /// `"map"`, `"folder"` ou `"tag"`.
        kind: &'static str,
        /// O id como veio.
        id: String,
    },
    /// O `doc_version` do pedido não é o do banco.
    #[error("map {map} must be saved from doc_version {current}, got {got}")]
    DocVersionConflict {
        /// O mapa.
        map: Uuid,
        /// A versão que está no banco.
        current: u64,
        /// A versão que o pedido trouxe.
        got: u64,
    },
    /// O corpo do documento passou do teto do `PUT /maps/{id}/document`.
    #[error("map document body must be at most {limit} bytes, got a larger body")]
    DocumentTooLarge {
        /// O teto em bytes (`MAX_MAP_DOCUMENT_BYTES`).
        limit: usize,
    },
    /// O repositório falhou (inclusive documento ilegível).
    #[error(transparent)]
    Repository(#[from] MapRepositoryError),
}

impl MapsError {
    /// Mapa que não é vivo do dono.
    pub(super) fn map_not_found(id: impl Into<String>) -> Self {
        Self::NotFound {
            kind: "map",
            id: id.into(),
        }
    }

    const fn status_and_code(&self) -> (StatusCode, LibraryErrorCode) {
        match self {
            Self::InvalidBody { .. } => (StatusCode::BAD_REQUEST, LibraryErrorCode::InvalidBody),
            Self::NotFound { .. } => (StatusCode::NOT_FOUND, LibraryErrorCode::NotFound),
            Self::DocVersionConflict { .. } => {
                (StatusCode::CONFLICT, LibraryErrorCode::DocVersionConflict)
            }
            Self::DocumentTooLarge { .. } => (
                StatusCode::PAYLOAD_TOO_LARGE,
                LibraryErrorCode::DocumentTooLarge,
            ),
            Self::Repository(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                LibraryErrorCode::Unexpected,
            ),
        }
    }

    fn log(&self, status: StatusCode) {
        if status.is_server_error() {
            self.log_failure();
            return;
        }
        self.log_refusal(status);
    }

    // O log mora em funções próprias: a expansão dos macros do `tracing` estoura o
    // `cognitive_complexity` de quem também decide.
    fn log_failure(&self) {
        tracing::error!(error = %self, "maps request failed");
    }

    fn log_refusal(&self, status: StatusCode) {
        tracing::info!(reason = %self, status = status.as_u16(), "maps request refused");
    }
}

impl IntoResponse for MapsError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        self.log(status);
        (status, Json(LibraryErrorBody { code })).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_found_is_404_citing_kind_and_id() {
        let error = MapsError::NotFound {
            kind: "folder",
            id: "f-1".into(),
        };

        assert_eq!(
            error.status_and_code(),
            (StatusCode::NOT_FOUND, LibraryErrorCode::NotFound)
        );
        assert!(error.to_string().contains("folder \"f-1\""), "{error}");
    }

    #[test]
    fn conflict_is_409_citing_both_versions() {
        let error = MapsError::DocVersionConflict {
            map: Uuid::nil(),
            current: 4,
            got: 3,
        };

        assert_eq!(
            error.status_and_code(),
            (StatusCode::CONFLICT, LibraryErrorCode::DocVersionConflict)
        );
        assert!(
            error.to_string().contains("doc_version 4, got 3"),
            "{error}"
        );
    }

    #[test]
    fn unreadable_document_is_500_citing_the_map() {
        let error = MapsError::Repository(MapRepositoryError::CorruptRow {
            id: Uuid::from_u128(5),
            reason: "unknown field".into(),
        });

        assert_eq!(
            error.status_and_code(),
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                LibraryErrorCode::Unexpected
            )
        );
        assert!(error.to_string().contains(&Uuid::from_u128(5).to_string()));
    }

    #[test]
    fn document_too_large_is_413_citing_the_limit() {
        let error = MapsError::DocumentTooLarge { limit: 8_388_608 };

        assert_eq!(
            error.status_and_code(),
            (
                StatusCode::PAYLOAD_TOO_LARGE,
                LibraryErrorCode::DocumentTooLarge
            )
        );
        assert!(
            error.to_string().contains("at most 8388608 bytes"),
            "{error}"
        );
    }

    #[test]
    fn invalid_body_is_400_citing_the_shape() {
        let error = MapsError::InvalidBody {
            expected: "query",
            reason: "two scopes".into(),
        };

        assert_eq!(error.status_and_code().0, StatusCode::BAD_REQUEST);
        assert!(error.to_string().contains("two scopes"));
    }
}
