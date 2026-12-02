//! Hash de senha com Argon2id: o único lugar do workspace que importa `argon2`.

use argon2::Argon2;
use argon2::password_hash::{
    Error as Argon2Error, PasswordHasher as _, PasswordVerifier as _, phc::PasswordHash as PhcHash,
};

use crate::ports::{PasswordHash, PasswordHashError, PasswordHasher};

/// [`PasswordHasher`] com Argon2id, parâmetros padrão do crate e sal do
/// gerador do sistema operacional.
///
/// # Examples
///
/// ```
/// use daidalos_server::infrastructure::Argon2PasswordHasher;
/// use daidalos_server::ports::PasswordHasher;
///
/// let hash = Argon2PasswordHasher.hash("dedalo-e-icaro")?;
/// assert!(hash.as_str().starts_with("$argon2id$"));
/// assert!(Argon2PasswordHasher.verify("dedalo-e-icaro", &hash)?);
/// # Ok::<(), daidalos_server::ports::PasswordHashError>(())
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct Argon2PasswordHasher;

impl PasswordHasher for Argon2PasswordHasher {
    fn hash(&self, password: &str) -> Result<PasswordHash, PasswordHashError> {
        let phc = Argon2::default()
            .hash_password(password.as_bytes())
            .map_err(|error| PasswordHashError::Hashing {
                reason: error.to_string(),
            })?;
        Ok(PasswordHash::new(phc.to_string()))
    }

    fn verify(&self, password: &str, hash: &PasswordHash) -> Result<bool, PasswordHashError> {
        let parsed = PhcHash::new(hash.as_str()).map_err(|_| PasswordHashError::malformed(hash))?;
        match Argon2::default().verify_password(password.as_bytes(), &parsed) {
            Ok(()) => Ok(true),
            Err(Argon2Error::PasswordInvalid) => Ok(false),
            Err(_) => Err(PasswordHashError::malformed(hash)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "dedalo-e-icaro";

    #[test]
    fn hash_is_argon2id_phc_and_verifies_the_right_password() {
        let hash = Argon2PasswordHasher.hash(PASSWORD).unwrap();

        assert!(hash.as_str().starts_with("$argon2id$"), "{hash:?}");
        assert!(Argon2PasswordHasher.verify(PASSWORD, &hash).unwrap());
    }

    #[test]
    fn verify_rejects_the_wrong_password() {
        let hash = Argon2PasswordHasher.hash(PASSWORD).unwrap();

        assert!(!Argon2PasswordHasher.verify("errada", &hash).unwrap());
    }

    #[test]
    fn same_password_gets_different_salts() {
        let first = Argon2PasswordHasher.hash(PASSWORD).unwrap();

        let second = Argon2PasswordHasher.hash(PASSWORD).unwrap();

        assert_ne!(first, second);
    }

    #[test]
    fn garbage_hash_is_malformed() {
        let result = Argon2PasswordHasher.verify(PASSWORD, &PasswordHash::new("lixo"));

        assert_eq!(
            result,
            Err(PasswordHashError::Malformed {
                algorithm: String::new()
            })
        );
    }

    #[test]
    fn unknown_algorithm_is_malformed_citing_only_the_prefix() {
        let hash = PasswordHash::new("$bcrypt$v=19$m=1,t=1,p=1$c2FsdHNhbHQ$aGFzaGhhc2g");

        let error = Argon2PasswordHasher.verify(PASSWORD, &hash).unwrap_err();

        assert_eq!(
            error,
            PasswordHashError::Malformed {
                algorithm: "bcrypt".to_owned()
            }
        );
        assert!(!error.to_string().contains("c2FsdHNhbHQ"), "{error}");
    }
}
