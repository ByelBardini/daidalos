//! Erro da lixeira: cada variante cita o valor e a forma esperada, e a resposta
//! leva o `LibraryErrorBody` do `daidalos-api`.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use daidalos_api::library::{LibraryErrorBody, LibraryErrorCode};
use daidalos_api::trash::TrashKind;

use super::repository::TrashRepositoryError;

/// Falha de uma rota de `/trash`.
///
/// # Examples
///
/// ```
/// use axum::http::StatusCode;
/// use axum::response::IntoResponse;
/// use daidalos_server::modules::trash::TrashError;
///
/// let error = TrashError::NotFound { kind: "map", id: "m-1".into() };
/// assert!(error.to_string().contains("\"m-1\""));
/// assert_eq!(error.into_response().status(), StatusCode::NOT_FOUND);
/// ```
#[derive(Debug, thiserror::Error)]
pub enum TrashError {
    /// Rota cujo `kind` não é `map` nem `folder`.
    #[error("trash request must be {expected}, got: {reason}")]
    InvalidPath {
        /// A forma esperada.
        expected: &'static str,
        /// O que o extrator recusou.
        reason: String,
    },
    /// Item que não está na lixeira do dono como apagado direto — inclusive o de outro dono.
    #[error("{kind} {id:?} must be an item in the session owner's trash, got none")]
    NotFound {
        /// `"map"` ou `"folder"`.
        kind: &'static str,
        /// O id como veio.
        id: String,
    },
    /// O repositório falhou (inclusive linha ilegível).
    #[error(transparent)]
    Repository(#[from] TrashRepositoryError),
}

impl TrashError {
    /// Item que não está na lixeira do dono.
    pub(super) fn not_found(kind: TrashKind, id: impl Into<String>) -> Self {
        Self::NotFound {
            kind: kind.as_str(),
            id: id.into(),
        }
    }

    const fn status_and_code(&self) -> (StatusCode, LibraryErrorCode) {
        match self {
            Self::InvalidPath { .. } => (StatusCode::BAD_REQUEST, LibraryErrorCode::InvalidBody),
            Self::NotFound { .. } => (StatusCode::NOT_FOUND, LibraryErrorCode::NotFound),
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
        tracing::error!(error = %self, "trash request failed");
    }

    fn log_refusal(&self, status: StatusCode) {
        tracing::info!(reason = %self, status = status.as_u16(), "trash request refused");
    }
}

impl IntoResponse for TrashError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        self.log(status);
        (status, Json(LibraryErrorBody { code })).into_response()
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn not_found_is_404_citing_kind_and_id() {
        let error = TrashError::not_found(TrashKind::Folder, "f-1");

        assert_eq!(
            error.status_and_code(),
            (StatusCode::NOT_FOUND, LibraryErrorCode::NotFound)
        );
        assert!(error.to_string().contains("folder \"f-1\""), "{error}");
    }

    #[test]
    fn unknown_kind_is_400_citing_the_shape() {
        let error = TrashError::InvalidPath {
            expected: "/trash/map|folder/{id}",
            reason: "unknown variant `tag`".into(),
        };

        assert_eq!(
            error.status_and_code(),
            (StatusCode::BAD_REQUEST, LibraryErrorCode::InvalidBody)
        );
        assert!(error.to_string().contains("`tag`"), "{error}");
    }

    #[test]
    fn corrupt_row_is_500_citing_the_item() {
        let error = TrashError::Repository(TrashRepositoryError::CorruptRow {
            id: Uuid::from_u128(5),
            reason: "count must be 0..=u32::MAX, got -1".into(),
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
}
