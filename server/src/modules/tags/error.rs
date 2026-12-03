//! Erro das tags: cada variante cita o valor e a forma esperada, e a resposta
//! leva o `LibraryErrorBody` do `daidalos-api`.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use daidalos_api::library::{LibraryErrorBody, LibraryErrorCode};

use super::repository::TagRepositoryError;
use crate::modules::maps::MapsError;

/// Falha de uma rota de `/tags` ou do `PUT /maps/{id}/tags`.
///
/// # Examples
///
/// ```
/// use axum::http::StatusCode;
/// use axum::response::IntoResponse;
/// use daidalos_server::modules::tags::TagsError;
///
/// let error = TagsError::Exists { name: "Masmorra".into() };
/// assert!(error.to_string().contains("Masmorra"));
/// assert_eq!(error.into_response().status(), StatusCode::CONFLICT);
/// ```
#[derive(Debug, thiserror::Error)]
pub enum TagsError {
    /// Corpo que não é o pedido esperado.
    #[error("tags request must be {expected}, got: {reason}")]
    InvalidBody {
        /// A forma esperada.
        expected: &'static str,
        /// O que o extrator recusou.
        reason: String,
    },
    /// Tag ou mapa que não é do dono — inclusive o de outro dono e o mapa na lixeira.
    #[error("{kind} {id:?} must be a live {kind} of the session owner, got none")]
    NotFound {
        /// `"tag"` ou `"map"`.
        kind: &'static str,
        /// O id como veio.
        id: String,
    },
    /// Outra tag do dono já tem o nome, sem diferenciar maiúscula.
    #[error("tag name must be unique per owner ignoring case, got {name:?} already in use")]
    Exists {
        /// O nome pedido.
        name: String,
    },
    /// O repositório falhou.
    #[error(transparent)]
    Repository(#[from] TagRepositoryError),
    /// Ler o mapa depois de trocar as tags falhou; responde como o `/maps`.
    #[error(transparent)]
    Maps(#[from] MapsError),
}

impl TagsError {
    /// Tag que não é do dono.
    pub(super) fn tag_not_found(id: impl Into<String>) -> Self {
        Self::NotFound {
            kind: "tag",
            id: id.into(),
        }
    }

    const fn status_and_code(&self) -> (StatusCode, LibraryErrorCode) {
        match self {
            Self::InvalidBody { .. } => (StatusCode::BAD_REQUEST, LibraryErrorCode::InvalidBody),
            Self::NotFound { .. } => (StatusCode::NOT_FOUND, LibraryErrorCode::NotFound),
            Self::Exists { .. } => (StatusCode::CONFLICT, LibraryErrorCode::TagExists),
            Self::Repository(_) | Self::Maps(_) => (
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
        tracing::error!(error = %self, "tags request failed");
    }

    fn log_refusal(&self, status: StatusCode) {
        tracing::info!(reason = %self, status = status.as_u16(), "tags request refused");
    }
}

impl IntoResponse for TagsError {
    fn into_response(self) -> Response {
        if let Self::Maps(error) = self {
            return error.into_response();
        }
        let (status, code) = self.status_and_code();
        self.log(status);
        (status, Json(LibraryErrorBody { code })).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exists_is_409_tag_exists() {
        let error = TagsError::Exists {
            name: "cidade".into(),
        };

        assert_eq!(
            error.status_and_code(),
            (StatusCode::CONFLICT, LibraryErrorCode::TagExists)
        );
    }

    #[test]
    fn not_found_is_404_citing_kind_and_id() {
        let error = TagsError::NotFound {
            kind: "map",
            id: "m-1".into(),
        };

        assert_eq!(error.status_and_code().0, StatusCode::NOT_FOUND);
        assert!(error.to_string().contains("map \"m-1\""), "{error}");
    }

    #[test]
    fn maps_error_answers_as_maps_does() {
        let error = TagsError::Maps(MapsError::NotFound {
            kind: "map",
            id: "m-1".into(),
        });

        assert_eq!(error.into_response().status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn invalid_body_is_400_citing_the_reason() {
        let error = TagsError::InvalidBody {
            expected: "JSON",
            reason: "at most 20 tags, got 21".into(),
        };

        assert_eq!(error.status_and_code().0, StatusCode::BAD_REQUEST);
        assert!(error.to_string().contains("got 21"));
    }
}
