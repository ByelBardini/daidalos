//! Erro do auth: login, logout, `/me` e o extrator `AuthUser`. O corpo de toda
//! resposta de erro é o `AuthErrorBody` do `daidalos-api`.

use std::net::IpAddr;

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use daidalos_api::auth::{AuthErrorBody, AuthErrorCode};

use super::repository::SessionRepositoryError;
use crate::modules::users::UserRepositoryError;
use crate::ports::PasswordHashError;

/// Por que a requisição não tem sessão válida; só vai para o log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnauthenticatedReason {
    /// Sem cabeçalho `Authorization`.
    MissingHeader,
    /// Cabeçalho que não é `Bearer <64 hex>`.
    MalformedToken,
    /// Token sem sessão no banco.
    UnknownSession,
    /// Sessão vencida (a linha foi apagada).
    ExpiredSession,
}

impl UnauthenticatedReason {
    const fn describe(self) -> &'static str {
        match self {
            Self::MissingHeader => "no Authorization header",
            Self::MalformedToken => "the bearer token is not 64 [0-9a-f]",
            Self::UnknownSession => "no session has this token",
            Self::ExpiredSession => "the session has expired",
        }
    }
}

/// Falha do login, do logout, do `/me` ou do extrator `AuthUser`.
///
/// Nenhuma variante carrega senha nem token: a mensagem vai para o log.
///
/// # Examples
///
/// ```
/// use axum::http::StatusCode;
/// use axum::response::IntoResponse;
/// use daidalos_server::modules::sessions::SessionsError;
///
/// let error = SessionsError::InvalidCredentials { username: "mestre".into() };
/// assert!(error.to_string().contains("\"mestre\""));
/// assert_eq!(error.into_response().status(), StatusCode::UNAUTHORIZED);
/// ```
#[derive(Debug, thiserror::Error)]
pub enum SessionsError {
    /// Corpo que não é um `LoginRequest` válido.
    #[error(
        "login body must be JSON {{\"username\": 1..=64 chars, \"password\": 1..=256 chars, \"remember\": bool}}, got: {reason}"
    )]
    InvalidBody {
        /// O que o extrator do JSON recusou.
        reason: String,
    },
    /// Usuário inexistente ou senha errada (a mesma resposta para os dois).
    #[error("username {username:?} does not exist or the password does not match")]
    InvalidCredentials {
        /// O usuário como foi digitado.
        username: String,
    },
    /// Mais de 5 tentativas de login no minuto para o mesmo IP + usuário.
    #[error("more than 5 login attempts in 60 s for username {username:?} from {ip}")]
    RateLimited {
        /// O IP de quem tentou.
        ip: IpAddr,
        /// O usuário em minúsculas (a chave do balde).
        username: String,
    },
    /// Requisição sem sessão válida.
    #[error(
        "request needs `Authorization: Bearer <64 [0-9a-f]>` of a live session: {}",
        .0.describe()
    )]
    Unauthenticated(UnauthenticatedReason),
    /// O banco das sessões falhou.
    #[error(transparent)]
    Sessions(#[from] SessionRepositoryError),
    /// O banco das contas falhou.
    #[error(transparent)]
    Users(#[from] UserRepositoryError),
    /// O hash guardado não pôde ser conferido.
    #[error(transparent)]
    Hashing(#[from] PasswordHashError),
}

impl SessionsError {
    const fn status_and_code(&self) -> (StatusCode, AuthErrorCode) {
        match self {
            Self::InvalidBody { .. } => (StatusCode::BAD_REQUEST, AuthErrorCode::InvalidBody),
            Self::InvalidCredentials { .. } => {
                (StatusCode::UNAUTHORIZED, AuthErrorCode::InvalidCredentials)
            }
            Self::RateLimited { .. } => (StatusCode::TOO_MANY_REQUESTS, AuthErrorCode::RateLimited),
            Self::Unauthenticated(_) => (StatusCode::UNAUTHORIZED, AuthErrorCode::Unauthenticated),
            Self::Sessions(_) | Self::Users(_) | Self::Hashing(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, AuthErrorCode::Unexpected)
            }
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
        tracing::error!(error = %self, "auth request failed");
    }

    fn log_refusal(&self, status: StatusCode) {
        tracing::info!(reason = %self, status = status.as_u16(), "auth request refused");
    }
}

impl IntoResponse for SessionsError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        self.log(status);
        (status, Json(AuthErrorBody { code })).into_response()
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;

    fn code_of(error: &SessionsError) -> (StatusCode, AuthErrorCode) {
        error.status_and_code()
    }

    #[test]
    fn invalid_body_is_400() {
        let error = SessionsError::InvalidBody { reason: "x".into() };

        assert_eq!(
            code_of(&error),
            (StatusCode::BAD_REQUEST, AuthErrorCode::InvalidBody)
        );
    }

    #[test]
    fn invalid_credentials_is_401() {
        let error = SessionsError::InvalidCredentials {
            username: "a".into(),
        };

        assert_eq!(
            code_of(&error),
            (StatusCode::UNAUTHORIZED, AuthErrorCode::InvalidCredentials)
        );
    }

    #[test]
    fn rate_limited_is_429() {
        let error = SessionsError::RateLimited {
            ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
            username: "a".into(),
        };

        assert_eq!(
            code_of(&error),
            (StatusCode::TOO_MANY_REQUESTS, AuthErrorCode::RateLimited)
        );
    }

    #[test]
    fn unauthenticated_is_401() {
        let error = SessionsError::Unauthenticated(UnauthenticatedReason::ExpiredSession);

        assert_eq!(
            code_of(&error),
            (StatusCode::UNAUTHORIZED, AuthErrorCode::Unauthenticated)
        );
    }

    #[test]
    fn hashing_failure_is_500_unexpected() {
        let error = SessionsError::Hashing(PasswordHashError::Hashing { reason: "x".into() });

        assert_eq!(
            code_of(&error),
            (StatusCode::INTERNAL_SERVER_ERROR, AuthErrorCode::Unexpected)
        );
    }

    #[test]
    fn rate_limited_response_has_no_retry_after() {
        let error = SessionsError::RateLimited {
            ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
            username: "mestre".into(),
        };

        let response = error.into_response();

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(response.headers().get("retry-after").is_none());
    }

    #[test]
    fn unauthenticated_message_cites_the_expected_shape_and_reason() {
        let error = SessionsError::Unauthenticated(UnauthenticatedReason::MalformedToken);

        let message = error.to_string();

        assert!(message.contains("Bearer <64 [0-9a-f]>"), "{message}");
        assert!(message.contains("not 64"), "{message}");
    }
}
