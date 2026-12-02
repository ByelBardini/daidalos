//! O extrator `AuthUser`: a identidade de toda rota autenticada vem daqui, nunca do corpo.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use daidalos_api::auth::SessionUser;
use uuid::Uuid;

use super::bearer::bearer_token;
use crate::app::AppState;
use crate::modules::sessions::{SessionsError, session_user};

/// O dono da sessão do `Authorization: Bearer`. Pedir este extrator no handler
/// já recusa com 401 a requisição sem sessão viva e renova a que passou da metade.
///
/// # Examples
///
/// ```
/// use axum::Json;
/// use daidalos_api::auth::MeResponse;
/// use daidalos_server::auth::AuthUser;
///
/// async fn get_me(auth: AuthUser) -> Json<MeResponse> {
///     Json(MeResponse { user: auth.user })
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    /// Id do dono: o `owner_id` que toda consulta de dado do usuário filtra.
    pub user_id: Uuid,
    /// O dono como a API devolve.
    pub user: SessionUser,
    /// A sessão do token.
    pub session_id: Uuid,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = SessionsError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(&parts.headers).map_err(SessionsError::Unauthenticated)?;
        let (session, user) = state.sessions.resolve(&token).await?;
        Ok(Self {
            user_id: user.id,
            user: session_user(&user),
            session_id: session.id,
        })
    }
}
