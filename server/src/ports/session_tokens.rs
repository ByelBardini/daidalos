//! Token de sessão como porta: o cliente guarda o token, o banco só o digest.

use std::fmt;

/// Tamanho do token em caracteres hexadecimais (32 bytes).
pub const SESSION_TOKEN_HEX_LEN: usize = 64;

const LOWER_HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// Emite tokens novos e calcula o digest que o banco guarda.
///
/// # Examples
///
/// ```
/// use daidalos_server::ports::{SessionToken, SessionTokens, TokenDigest};
///
/// struct AllZeros;
/// impl SessionTokens for AllZeros {
///     fn issue(&self) -> SessionToken {
///         SessionToken::from_bytes([0; 32])
///     }
///     fn digest(&self, _token: &SessionToken) -> TokenDigest {
///         TokenDigest([0; 32])
///     }
/// }
///
/// assert_eq!(AllZeros.issue().as_str(), "0".repeat(64));
/// ```
pub trait SessionTokens: Send + Sync {
    /// Um token novo e imprevisível.
    fn issue(&self) -> SessionToken;

    /// O digest do token, que é o que o banco guarda e procura.
    fn digest(&self, token: &SessionToken) -> TokenDigest;
}

/// Token Bearer de sessão: 64 caracteres `[0-9a-f]`.
///
/// O `Debug` nunca mostra o valor.
///
/// # Examples
///
/// ```
/// use daidalos_server::ports::SessionToken;
///
/// let token = SessionToken::parse(&"ab".repeat(32))?;
/// assert_eq!(format!("{token:?}"), "SessionToken(***)");
/// assert!(SessionToken::parse("curto").is_err());
/// # Ok::<(), daidalos_server::ports::SessionTokenError>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct SessionToken(String);

impl SessionToken {
    /// Lê o token do cabeçalho `Authorization`.
    ///
    /// # Errors
    ///
    /// [`SessionTokenError`] quando o tamanho não é 64 ou há caractere fora de
    /// `[0-9a-f]`; o erro cita o tamanho ou a posição, nunca o texto recebido.
    pub fn parse(text: &str) -> Result<Self, SessionTokenError> {
        if text.len() != SESSION_TOKEN_HEX_LEN {
            return Err(SessionTokenError::Length { len: text.len() });
        }
        let invalid = text.bytes().position(|byte| !is_lower_hex(byte));
        if let Some(position) = invalid {
            return Err(SessionTokenError::InvalidCharacter { position });
        }
        Ok(Self(text.to_owned()))
    }

    /// O token cujo texto são os 32 bytes em hexadecimal minúsculo.
    #[must_use]
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        let mut text = String::with_capacity(SESSION_TOKEN_HEX_LEN);
        for byte in bytes {
            text.push(lower_hex_digit(byte >> 4));
            text.push(lower_hex_digit(byte & 0x0f));
        }
        Self(text)
    }

    /// O texto do token, para devolver ao cliente no login.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SessionToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SessionToken(***)")
    }
}

fn is_lower_hex(byte: u8) -> bool {
    matches!(byte, b'0'..=b'9' | b'a'..=b'f')
}

fn lower_hex_digit(nibble: u8) -> char {
    let digit = LOWER_HEX_DIGITS
        .get(usize::from(nibble))
        .copied()
        .unwrap_or(b'0');
    char::from(digit)
}

/// O digest SHA-256 de um [`SessionToken`]: o que a tabela `sessions` guarda.
///
/// # Examples
///
/// ```
/// use daidalos_server::ports::TokenDigest;
///
/// let digest = TokenDigest([7; 32]);
/// assert_eq!(digest.0.len(), 32);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TokenDigest(pub [u8; 32]);

/// Token com forma errada; nunca cita o texto recebido.
///
/// # Examples
///
/// ```
/// use daidalos_server::ports::{SessionToken, SessionTokenError};
///
/// let error = SessionToken::parse("abc").unwrap_err();
/// assert_eq!(error, SessionTokenError::Length { len: 3 });
/// ```
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SessionTokenError {
    /// O token não tem 64 caracteres.
    #[error("token de sessão deve ter 64 caracteres [0-9a-f], veio com {len}")]
    Length {
        /// Tamanho recebido, em bytes.
        len: usize,
    },
    /// Há caractere fora de `[0-9a-f]` (maiúscula inclusive).
    #[error(
        "token de sessão deve ter só caracteres [0-9a-f] (64 no total), caractere inválido na posição {position}"
    )]
    InvalidCharacter {
        /// Posição (em bytes, a partir de 0) do primeiro caractere inválido.
        position: usize,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_accepts_64_lower_hex() {
        let text = "0123456789abcdef".repeat(4);

        let token = SessionToken::parse(&text).unwrap();

        assert_eq!(token.as_str(), text);
    }

    #[test]
    fn parse_rejects_63_chars_citing_the_length() {
        let text = "a".repeat(63);

        let error = SessionToken::parse(&text).unwrap_err();

        assert_eq!(error, SessionTokenError::Length { len: 63 });
        assert!(error.to_string().contains("63"));
        assert!(!error.to_string().contains(&text));
    }

    #[test]
    fn parse_rejects_single_g_without_echoing_it() {
        let error = SessionToken::parse("G").unwrap_err();

        assert_eq!(error, SessionTokenError::Length { len: 1 });
        assert!(!error.to_string().contains('G'), "{error}");
    }

    #[test]
    fn parse_rejects_g_inside_a_64_char_token() {
        let text = format!("{}G", "a".repeat(63));

        let error = SessionToken::parse(&text).unwrap_err();

        assert_eq!(error, SessionTokenError::InvalidCharacter { position: 63 });
        assert!(!error.to_string().contains('G'), "{error}");
    }

    #[test]
    fn parse_rejects_uppercase_hex() {
        let text = "ABCDEF0123456789".repeat(4);

        let error = SessionToken::parse(&text).unwrap_err();

        assert_eq!(error, SessionTokenError::InvalidCharacter { position: 0 });
        assert!(!error.to_string().contains("ABCDEF"), "{error}");
    }

    #[test]
    fn debug_never_shows_the_token() {
        let token = SessionToken::from_bytes([0xab; 32]);

        let shown = format!("{token:?}");

        assert_eq!(shown, "SessionToken(***)");
        assert!(!shown.contains("ab"));
    }

    #[test]
    fn from_bytes_writes_lower_hex_big_end_first() {
        let mut bytes = [0u8; 32];
        bytes[0] = 0xa1;
        bytes[31] = 0x0f;

        let token = SessionToken::from_bytes(bytes);

        assert_eq!(token.as_str(), format!("a1{}0f", "0".repeat(60)));
    }
}
