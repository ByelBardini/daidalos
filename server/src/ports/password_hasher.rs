//! Hash de senha como porta: o argon2 só existe no adaptador.

use std::fmt;

const ALGORITHM_PREFIX_MAX_CHARS: usize = 16;

/// Gera e confere hashes de senha.
///
/// # Examples
///
/// ```
/// use daidalos_server::ports::{PasswordHash, PasswordHashError, PasswordHasher};
///
/// struct Reversed;
/// impl PasswordHasher for Reversed {
///     fn hash(&self, password: &str) -> Result<PasswordHash, PasswordHashError> {
///         Ok(PasswordHash::new(password.chars().rev().collect::<String>()))
///     }
///     fn verify(&self, password: &str, hash: &PasswordHash) -> Result<bool, PasswordHashError> {
///         Ok(self.hash(password)?.as_str() == hash.as_str())
///     }
/// }
///
/// let hash = Reversed.hash("icaro")?;
/// assert!(Reversed.verify("icaro", &hash)?);
/// # Ok::<(), PasswordHashError>(())
/// ```
pub trait PasswordHasher: Send + Sync {
    /// O hash da senha, com sal novo.
    ///
    /// # Errors
    ///
    /// [`PasswordHashError::Hashing`] quando o algoritmo falha.
    fn hash(&self, password: &str) -> Result<PasswordHash, PasswordHashError>;

    /// `true` quando `password` é a senha do `hash`, `false` quando não é.
    ///
    /// # Errors
    ///
    /// [`PasswordHashError::Malformed`] quando o hash guardado não é lido.
    fn verify(&self, password: &str, hash: &PasswordHash) -> Result<bool, PasswordHashError>;
}

/// O hash guardado de uma senha, no formato PHC (`$argon2id$v=19$...`).
///
/// O `Debug` mostra só o prefixo do algoritmo.
///
/// # Examples
///
/// ```
/// use daidalos_server::ports::PasswordHash;
///
/// let hash = PasswordHash::new("$argon2id$v=19$m=19456,t=2,p=1$c2Fs$aGFzaA");
/// assert_eq!(hash.algorithm_prefix(), "argon2id");
/// assert_eq!(format!("{hash:?}"), "PasswordHash($argon2id$***)");
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct PasswordHash(String);

impl PasswordHash {
    /// Embrulha o texto PHC como veio (do algoritmo ou do banco); quem confere
    /// a forma é o [`PasswordHasher::verify`].
    pub fn new(phc: impl Into<String>) -> Self {
        Self(phc.into())
    }

    /// O texto PHC completo, para gravar no banco.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// O identificador do algoritmo entre o primeiro e o segundo `$` (até 16
    /// caracteres), ou vazio quando o texto não começa com `$`.
    #[must_use]
    pub fn algorithm_prefix(&self) -> String {
        let Some(rest) = self.0.strip_prefix('$') else {
            return String::new();
        };
        let identifier = rest.split('$').next().unwrap_or_default();
        identifier
            .chars()
            .take(ALGORITHM_PREFIX_MAX_CHARS)
            .collect()
    }
}

impl fmt::Debug for PasswordHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "PasswordHash(${}$***)", self.algorithm_prefix())
    }
}

/// Falha ao gerar ou conferir um hash de senha.
///
/// # Examples
///
/// ```
/// use daidalos_server::ports::{PasswordHash, PasswordHashError};
///
/// let error = PasswordHashError::malformed(&PasswordHash::new("lixo"));
/// assert!(error.to_string().contains("PHC"));
/// ```
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PasswordHashError {
    /// O hash guardado não está no formato PHC que o algoritmo lê.
    #[error(
        "hash de senha malformado: esperado texto PHC \"$argon2id$v=19$m=...,t=...,p=...$<sal>$<hash>\", prefixo do algoritmo recebido {algorithm:?}"
    )]
    Malformed {
        /// O prefixo do algoritmo do hash recebido (nunca o hash inteiro).
        algorithm: String,
    },
    /// O algoritmo falhou ao gerar o hash.
    #[error("falha ao gerar o hash da senha: {reason}")]
    Hashing {
        /// O motivo dado pelo algoritmo.
        reason: String,
    },
}

impl PasswordHashError {
    /// O erro de hash malformado, citando só o prefixo do algoritmo.
    #[must_use]
    pub fn malformed(hash: &PasswordHash) -> Self {
        Self::Malformed {
            algorithm: hash.algorithm_prefix(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn algorithm_prefix_reads_the_identifier_between_dollars() {
        let hash = PasswordHash::new("$argon2id$v=19$m=1,t=1,p=1$c2Fs$aGFzaA");

        assert_eq!(hash.algorithm_prefix(), "argon2id");
    }

    #[test]
    fn algorithm_prefix_is_empty_without_leading_dollar() {
        assert_eq!(PasswordHash::new("lixo").algorithm_prefix(), "");
    }

    #[test]
    fn algorithm_prefix_is_capped_at_sixteen_chars() {
        let hash = PasswordHash::new(format!("${}", "x".repeat(40)));

        assert_eq!(hash.algorithm_prefix(), "x".repeat(16));
    }

    #[test]
    fn debug_hides_everything_after_the_algorithm() {
        let hash = PasswordHash::new("$argon2id$v=19$segredo");

        assert_eq!(format!("{hash:?}"), "PasswordHash($argon2id$***)");
    }

    #[test]
    fn malformed_error_cites_only_the_prefix() {
        let hash = PasswordHash::new("$bcrypt$segredo-do-banco");

        let message = PasswordHashError::malformed(&hash).to_string();

        assert!(message.contains("\"bcrypt\""), "{message}");
        assert!(!message.contains("segredo"), "{message}");
    }
}
