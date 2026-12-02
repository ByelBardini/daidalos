//! Erros do módulo de usuários: citam o valor e a forma esperada, nunca a senha.

use super::repository::UserRepositoryError;
use crate::ports::PasswordHashError;

/// Por que a conta não foi criada.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::users::UsersError;
///
/// let error = UsersError::InvalidPassword { length: 7 };
/// assert_eq!(error.to_string(), "password must be 8..=256 chars, got 7 chars");
/// ```
#[derive(Debug, thiserror::Error)]
pub enum UsersError {
    /// O nome não tem a forma de um login.
    #[error(
        "username must be 3..=32 chars of a-z 0-9 . _ -, starting with a letter or digit, got {username:?} ({length} chars)"
    )]
    InvalidUsername {
        /// O nome como veio.
        username: String,
        /// Quantos caracteres ele tem.
        length: usize,
    },
    /// A senha tem tamanho fora da faixa; o texto não é citado.
    #[error("password must be 8..=256 chars, got {length} chars")]
    InvalidPassword {
        /// Quantos caracteres ela tem.
        length: usize,
    },
    /// O hash da senha falhou.
    #[error(transparent)]
    Hashing(#[from] PasswordHashError),
    /// O repositório recusou ou falhou (nome repetido inclusive).
    #[error(transparent)]
    Repository(#[from] UserRepositoryError),
}
