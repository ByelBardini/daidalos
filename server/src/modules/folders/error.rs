//! Erro das pastas: cada variante cita o id e a forma esperada, e a resposta
//! leva o `LibraryErrorBody` do `daidalos-api`.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use daidalos_api::library::{LibraryErrorBody, LibraryErrorCode};
use daidalos_core::library::{FolderTreeError, MAX_FOLDER_DEPTH};
use uuid::Uuid;

use super::repository::FolderRepositoryError;

/// Falha de `GET`, `POST`, `PATCH` ou `DELETE` em `/folders`.
///
/// # Examples
///
/// ```
/// use axum::http::StatusCode;
/// use axum::response::IntoResponse;
/// use daidalos_server::modules::folders::FoldersError;
///
/// let error = FoldersError::TooDeep { target: None, depth: 17 };
/// assert!(error.to_string().contains("got 17"));
/// assert_eq!(error.into_response().status(), StatusCode::UNPROCESSABLE_ENTITY);
/// ```
#[derive(Debug, thiserror::Error)]
pub enum FoldersError {
    /// Corpo que não é o pedido esperado (JSON, campo desconhecido, nome fora da regra).
    #[error("folder body must be {expected}, got: {reason}")]
    InvalidBody {
        /// A forma esperada.
        expected: &'static str,
        /// O que o extrator do JSON recusou.
        reason: String,
    },
    /// Pasta (ou pai, ou destino) que não é viva do dono — inclusive a de outro dono.
    #[error("folder {folder:?} must be a live folder of the session owner, got none")]
    NotFound {
        /// O id como veio.
        folder: String,
    },
    /// Destino na própria subárvore.
    #[error("folder {folder} must move outside its own subtree, got target {target}")]
    IntoItself {
        /// A pasta movida.
        folder: Uuid,
        /// O destino, dentro dela.
        target: Uuid,
    },
    /// A pasta mais funda passaria do limite.
    #[error("folder under {target:?} must stay at depth <= {MAX_FOLDER_DEPTH}, got {depth}")]
    TooDeep {
        /// O pai pedido (`None` é a raiz).
        target: Option<Uuid>,
        /// O nível em que a pasta mais funda ficaria.
        depth: u8,
    },
    /// As pastas vivas do banco não formam árvore.
    #[error("the live folders must form a tree, got: {0}")]
    CorruptTree(#[source] FolderTreeError<Uuid>),
    /// O repositório falhou.
    #[error(transparent)]
    Repository(#[from] FolderRepositoryError),
}

impl FoldersError {
    const fn status_and_code(&self) -> (StatusCode, LibraryErrorCode) {
        match self {
            Self::InvalidBody { .. } => (StatusCode::BAD_REQUEST, LibraryErrorCode::InvalidBody),
            Self::NotFound { .. } => (StatusCode::NOT_FOUND, LibraryErrorCode::NotFound),
            Self::IntoItself { .. } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                LibraryErrorCode::FolderIntoItself,
            ),
            Self::TooDeep { .. } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                LibraryErrorCode::FolderTooDeep,
            ),
            Self::CorruptTree(_) | Self::Repository(_) => (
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
        tracing::error!(error = %self, "folders request failed");
    }

    fn log_refusal(&self, status: StatusCode) {
        tracing::info!(reason = %self, status = status.as_u16(), "folders request refused");
    }
}

impl IntoResponse for FoldersError {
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
    fn not_found_is_404() {
        let error = FoldersError::NotFound { folder: "x".into() };

        assert_eq!(
            error.status_and_code(),
            (StatusCode::NOT_FOUND, LibraryErrorCode::NotFound)
        );
    }

    #[test]
    fn into_itself_is_422_citing_both_ids() {
        let error = FoldersError::IntoItself {
            folder: Uuid::from_u128(1),
            target: Uuid::from_u128(3),
        };

        assert_eq!(
            error.status_and_code().1,
            LibraryErrorCode::FolderIntoItself
        );
        assert!(error.to_string().contains(&Uuid::from_u128(3).to_string()));
    }

    #[test]
    fn invalid_body_is_400_citing_the_shape() {
        let error = FoldersError::InvalidBody {
            expected: "{\"name\"}",
            reason: "missing field".into(),
        };

        assert_eq!(error.status_and_code().0, StatusCode::BAD_REQUEST);
        assert!(error.to_string().contains("missing field"));
    }

    #[test]
    fn corrupt_tree_is_500() {
        let error = FoldersError::CorruptTree(FolderTreeError::Cycle {
            folder: Uuid::nil(),
        });

        assert_eq!(
            error.status_and_code(),
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                LibraryErrorCode::Unexpected
            )
        );
    }
}
