//! `POST /auth/login`, `POST /auth/logout` e `GET /me`: o pedido de login, a
//! sessão devolvida e o corpo de todo erro do auth.
//!
//! Nenhum `Debug` daqui mostra senha nem token: os dois chegam a logs.

use std::fmt;

use serde::{Deserialize, Serialize};

const USERNAME_MAX_CHARS: usize = 64;
const PASSWORD_MAX_CHARS: usize = 256;
const HIDDEN_SECRET: &str = "***";

/// Corpo do `POST /auth/login`, validado na construção: `username` sem espaço
/// nas pontas com 1..=64 caracteres e `password` com 1..=256 caracteres (sem
/// trim: espaço é parte da senha). O JSON passa pelo mesmo [`LoginRequest::new`].
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::LoginRequest;
///
/// let request = LoginRequest::new("  mestre ", "dedalo-e-icaro", true)?;
/// assert_eq!(request.username(), "mestre");
/// assert!(!format!("{request:?}").contains("dedalo-e-icaro"));
/// # Ok::<(), daidalos_api::auth::LoginRequestError>(())
/// ```
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, try_from = "RawLoginRequest")]
pub struct LoginRequest {
    username: String,
    password: String,
    remember: bool,
}

impl LoginRequest {
    /// Valida e monta o pedido; `username` perde o espaço das pontas.
    ///
    /// # Errors
    ///
    /// [`LoginRequestError`] quando o usuário ou a senha está vazio ou passa
    /// do limite; a mensagem cita o tamanho, nunca a senha.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::auth::{LoginRequest, LoginRequestError};
    ///
    /// let refused = LoginRequest::new("   ", "senha", false);
    /// assert_eq!(refused, Err(LoginRequestError::EmptyUsername));
    /// ```
    pub fn new(
        username: impl Into<String>,
        password: impl Into<String>,
        remember: bool,
    ) -> Result<Self, LoginRequestError> {
        Ok(Self {
            username: validated_username(&username.into())?,
            password: validated_password(password.into())?,
            remember,
        })
    }

    /// O usuário, já sem espaço nas pontas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::auth::LoginRequest;
    ///
    /// let request = LoginRequest::new(" mestre", "senha", false)?;
    /// assert_eq!(request.username(), "mestre");
    /// # Ok::<(), daidalos_api::auth::LoginRequestError>(())
    /// ```
    #[must_use]
    pub fn username(&self) -> &str {
        &self.username
    }

    /// A senha como foi digitada, espaços inclusive.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::auth::LoginRequest;
    ///
    /// let request = LoginRequest::new("mestre", " a ", false)?;
    /// assert_eq!(request.password(), " a ");
    /// # Ok::<(), daidalos_api::auth::LoginRequestError>(())
    /// ```
    #[must_use]
    pub fn password(&self) -> &str {
        &self.password
    }

    /// Se a sessão é persistente ("Manter conectado").
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::auth::LoginRequest;
    ///
    /// let request = LoginRequest::new("mestre", "senha", true)?;
    /// assert!(request.remember());
    /// # Ok::<(), daidalos_api::auth::LoginRequestError>(())
    /// ```
    #[must_use]
    pub const fn remember(&self) -> bool {
        self.remember
    }
}

impl fmt::Debug for LoginRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LoginRequest")
            .field("username", &self.username)
            .field("password", &HIDDEN_SECRET)
            .field("remember", &self.remember)
            .finish()
    }
}

/// A forma crua do JSON, antes da validação do [`LoginRequest`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLoginRequest {
    username: String,
    password: String,
    remember: bool,
}

impl TryFrom<RawLoginRequest> for LoginRequest {
    type Error = LoginRequestError;

    fn try_from(raw: RawLoginRequest) -> Result<Self, Self::Error> {
        Self::new(raw.username, raw.password, raw.remember)
    }
}

fn validated_username(raw: &str) -> Result<String, LoginRequestError> {
    let trimmed = raw.trim();
    let length = trimmed.chars().count();
    if length == 0 {
        return Err(LoginRequestError::EmptyUsername);
    }
    if length > USERNAME_MAX_CHARS {
        return Err(LoginRequestError::UsernameTooLong { length });
    }
    Ok(trimmed.to_owned())
}

fn validated_password(password: String) -> Result<String, LoginRequestError> {
    let length = password.chars().count();
    if length == 0 {
        return Err(LoginRequestError::EmptyPassword);
    }
    if length > PASSWORD_MAX_CHARS {
        return Err(LoginRequestError::PasswordTooLong { length });
    }
    Ok(password)
}

/// Por que um [`LoginRequest`] foi recusado. Cita o tamanho recebido e a faixa
/// esperada, nunca a senha.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::LoginRequestError;
///
/// let message = LoginRequestError::PasswordTooLong { length: 257 }.to_string();
/// assert!(message.contains("257"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginRequestError {
    /// O usuário ficou vazio depois do trim.
    EmptyUsername,
    /// O usuário passou de 64 caracteres depois do trim.
    UsernameTooLong {
        /// Quantos caracteres chegaram.
        length: usize,
    },
    /// A senha veio vazia.
    EmptyPassword,
    /// A senha passou de 256 caracteres.
    PasswordTooLong {
        /// Quantos caracteres chegaram.
        length: usize,
    },
}

impl fmt::Display for LoginRequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (field, max, length) = match *self {
            Self::EmptyUsername => ("username", USERNAME_MAX_CHARS, 0),
            Self::UsernameTooLong { length } => ("username", USERNAME_MAX_CHARS, length),
            Self::EmptyPassword => ("password", PASSWORD_MAX_CHARS, 0),
            Self::PasswordTooLong { length } => ("password", PASSWORD_MAX_CHARS, length),
        };
        write!(
            formatter,
            "{field} must have 1..={max} characters, got {length}"
        )
    }
}

impl std::error::Error for LoginRequestError {}

/// O papel da conta; serializa em minúsculas (`"admin"`, `"user"`).
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::UserRole;
///
/// assert_ne!(UserRole::Admin, UserRole::User);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UserRole {
    /// Dono da instância.
    Admin,
    /// Conta comum.
    User,
}

/// Quem está na sessão. O `id` vai como texto: o crate não depende de `uuid`.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::{SessionUser, UserRole};
///
/// let user = SessionUser { id: "1".into(), username: "mestre".into(), role: UserRole::Admin };
/// assert_eq!(user.username, "mestre");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionUser {
    /// Id da conta, como texto.
    pub id: String,
    /// Nome de usuário da conta.
    pub username: String,
    /// Papel da conta.
    pub role: UserRole,
}

/// Resposta do `POST /auth/login`: o token Bearer e a conta. O `Debug` não
/// mostra o token.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::{LoginResponse, SessionUser, UserRole};
///
/// let user = SessionUser { id: "1".into(), username: "mestre".into(), role: UserRole::User };
/// let response = LoginResponse { token: "segredo".into(), user };
/// assert!(!format!("{response:?}").contains("segredo"));
/// ```
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginResponse {
    /// Token opaco para o cabeçalho `Authorization: Bearer`.
    pub token: String,
    /// A conta que entrou.
    pub user: SessionUser,
}

impl fmt::Debug for LoginResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LoginResponse")
            .field("token", &HIDDEN_SECRET)
            .field("user", &self.user)
            .finish()
    }
}

/// Resposta do `GET /me`: a conta da sessão do token.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::{MeResponse, SessionUser, UserRole};
///
/// let user = SessionUser { id: "1".into(), username: "mestre".into(), role: UserRole::User };
/// assert_eq!(MeResponse { user }.user.role, UserRole::User);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeResponse {
    /// A conta da sessão.
    pub user: SessionUser,
}

/// O motivo de um erro do auth; serializa em `SCREAMING_SNAKE_CASE`.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::AuthErrorCode;
///
/// assert_ne!(AuthErrorCode::InvalidCredentials, AuthErrorCode::RateLimited);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuthErrorCode {
    /// O corpo não tem a forma ou as faixas do [`LoginRequest`].
    InvalidBody,
    /// Usuário ou senha incorretos (sem dizer qual).
    InvalidCredentials,
    /// Sem token, ou token vencido ou desconhecido.
    Unauthenticated,
    /// Tentativas demais; sem tempo de espera exposto.
    RateLimited,
    /// Falha do servidor.
    Unexpected,
}

/// Corpo de todo erro do auth: só o código, sem mensagem livre nem tempo de
/// espera.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::{AuthErrorBody, AuthErrorCode};
///
/// let body = AuthErrorBody { code: AuthErrorCode::Unauthenticated };
/// assert_eq!(body.code, AuthErrorCode::Unauthenticated);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthErrorBody {
    /// O motivo.
    pub code: AuthErrorCode,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Result<LoginRequest, serde_json::Error> {
        serde_json::from_str(json)
    }

    fn session_user() -> SessionUser {
        SessionUser {
            id: "7".into(),
            username: "mestre".into(),
            role: UserRole::Admin,
        }
    }

    #[test]
    fn valid_json_builds_the_request_with_its_three_values() {
        let request =
            parse(r#"{"username":"mestre","password":"dedalo-e-icaro","remember":true}"#).unwrap();
        assert_eq!(request.username(), "mestre");
        assert_eq!(request.password(), "dedalo-e-icaro");
        assert!(request.remember());
    }

    #[test]
    fn username_is_trimmed() {
        let request = LoginRequest::new("  mestre ", "senha", false).unwrap();
        assert_eq!(request.username(), "mestre");
    }

    #[test]
    fn username_with_64_chars_is_accepted_and_65_is_refused_with_length() {
        assert!(LoginRequest::new("u".repeat(64), "senha", false).is_ok());
        let refused = LoginRequest::new("u".repeat(65), "senha", false).unwrap_err();
        assert_eq!(refused, LoginRequestError::UsernameTooLong { length: 65 });
        assert!(refused.to_string().contains("65"), "{refused}");
        assert!(refused.to_string().contains("1..=64"), "{refused}");
    }

    #[test]
    fn username_length_counts_chars_not_bytes() {
        assert!(LoginRequest::new("é".repeat(64), "senha", false).is_ok());
    }

    #[test]
    fn empty_or_blank_username_is_refused() {
        for username in ["", "   "] {
            let refused = LoginRequest::new(username, "senha", false);
            assert_eq!(
                refused,
                Err(LoginRequestError::EmptyUsername),
                "{username:?}"
            );
        }
    }

    #[test]
    fn password_with_256_chars_is_accepted_and_257_is_refused_with_length() {
        assert!(LoginRequest::new("mestre", "p".repeat(256), false).is_ok());
        let refused = LoginRequest::new("mestre", "p".repeat(257), false).unwrap_err();
        assert_eq!(refused, LoginRequestError::PasswordTooLong { length: 257 });
        assert!(refused.to_string().contains("257"), "{refused}");
        assert!(refused.to_string().contains("1..=256"), "{refused}");
    }

    #[test]
    fn empty_password_is_refused() {
        let refused = LoginRequest::new("mestre", "", false);
        assert_eq!(refused, Err(LoginRequestError::EmptyPassword));
    }

    #[test]
    fn password_keeps_its_spaces() {
        let request = LoginRequest::new("mestre", " a ", false).unwrap();
        assert_eq!(request.password(), " a ");
    }

    #[test]
    fn json_with_invalid_username_is_refused_by_the_same_rule() {
        let refused = parse(r#"{"username":"  ","password":"senha","remember":true}"#);
        let message = refused.unwrap_err().to_string();
        assert!(message.contains("username must have 1..=64"), "{message}");
    }

    #[test]
    fn unknown_field_is_refused_citing_it() {
        let refused =
            parse(r#"{"username":"mestre","password":"senha","remember":true,"email":"x"}"#);
        let message = refused.unwrap_err().to_string();
        assert!(message.contains("unknown field `email`"), "{message}");
    }

    #[test]
    fn missing_remember_is_refused() {
        let refused = parse(r#"{"username":"mestre","password":"senha"}"#);
        let message = refused.unwrap_err().to_string();
        assert!(message.contains("missing field `remember`"), "{message}");
    }

    #[test]
    fn debug_of_request_and_response_hides_password_and_token() {
        let request = LoginRequest::new("mestre", "dedalo-e-icaro", true).unwrap();
        let response = LoginResponse {
            token: "token-secreto".into(),
            user: session_user(),
        };
        let debug = format!("{request:?} {response:?}");
        assert!(!debug.contains("dedalo-e-icaro"), "{debug}");
        assert!(!debug.contains("token-secreto"), "{debug}");
        assert!(debug.contains("mestre"), "{debug}");
    }

    #[test]
    fn error_message_never_contains_the_password() {
        let password = "x".repeat(300);
        let refused = LoginRequest::new("mestre", password.as_str(), false).unwrap_err();
        assert!(!refused.to_string().contains(&password));
    }

    #[test]
    fn user_role_round_trips_in_lowercase() {
        assert_eq!(
            serde_json::to_string(&UserRole::Admin).unwrap(),
            r#""admin""#
        );
        let parsed: UserRole = serde_json::from_str(r#""admin""#).unwrap();
        assert_eq!(parsed, UserRole::Admin);
    }

    #[test]
    fn auth_error_body_round_trips_in_screaming_snake_case() {
        let body = AuthErrorBody {
            code: AuthErrorCode::RateLimited,
        };
        let json = serde_json::to_string(&body).unwrap();
        assert_eq!(json, r#"{"code":"RATE_LIMITED"}"#);
        assert_eq!(serde_json::from_str::<AuthErrorBody>(&json).unwrap(), body);
    }

    #[test]
    fn login_response_serializes_token_and_user() {
        let response = LoginResponse {
            token: "abc".into(),
            user: session_user(),
        };
        let json = serde_json::to_string(&response).unwrap();
        let expected = r#"{"token":"abc","user":{"id":"7","username":"mestre","role":"admin"}}"#;
        assert_eq!(json, expected);
    }

    #[test]
    fn login_request_serializes_and_reads_back() {
        let request = LoginRequest::new("mestre", "senha", true).unwrap();
        let json = serde_json::to_string(&request).unwrap();
        assert_eq!(parse(&json).unwrap(), request);
    }
}
