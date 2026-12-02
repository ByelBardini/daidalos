//! Tokens de sessão aleatórios e o digest SHA-256: o único lugar que importa
//! `rand` e `sha2`.

use rand::Rng as _;
use sha2::{Digest as _, Sha256};

use crate::ports::{SessionToken, SessionTokens, TokenDigest};

/// [`SessionTokens`] com 32 bytes do gerador criptográfico da thread (`ChaCha`
/// semeado pelo sistema operacional) e digest `SHA-256`.
///
/// # Examples
///
/// ```
/// use daidalos_server::infrastructure::RandomSessionTokens;
/// use daidalos_server::ports::SessionTokens;
///
/// let token = RandomSessionTokens.issue();
/// assert_eq!(token.as_str().len(), 64);
/// assert_eq!(RandomSessionTokens.digest(&token), RandomSessionTokens.digest(&token));
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct RandomSessionTokens;

impl SessionTokens for RandomSessionTokens {
    fn issue(&self) -> SessionToken {
        let mut bytes = [0u8; 32];
        rand::rng().fill_bytes(&mut bytes);
        SessionToken::from_bytes(bytes)
    }

    fn digest(&self, token: &SessionToken) -> TokenDigest {
        TokenDigest(Sha256::digest(token.as_str().as_bytes()).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issued_token_has_64_lower_hex_chars() {
        let token = RandomSessionTokens.issue();

        assert_eq!(token.as_str().len(), 64);
        assert!(SessionToken::parse(token.as_str()).is_ok());
    }

    #[test]
    fn two_issued_tokens_differ() {
        assert_ne!(RandomSessionTokens.issue(), RandomSessionTokens.issue());
    }

    #[test]
    fn digest_is_sha256_of_the_hex_text() {
        // SHA-256 de "0" * 64, calculado fora: `printf '0%.0s' {1..64} | sha256sum`.
        let token = SessionToken::from_bytes([0; 32]);
        let expected = "60e05bd1b195af2f94112fa7197a5c88289058840ce7c6df9693756bc6250f55";

        let digest = RandomSessionTokens.digest(&token);

        assert_eq!(SessionToken::from_bytes(digest.0).as_str(), expected);
    }
}
