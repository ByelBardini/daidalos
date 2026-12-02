//! O token do cabeçalho `Authorization: Bearer <token>`.

use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;

use crate::modules::sessions::UnauthenticatedReason;
use crate::ports::SessionToken;

const BEARER_PREFIX: &str = "Bearer ";

/// O token do `Authorization: Bearer <64 hex>`.
///
/// # Errors
///
/// [`UnauthenticatedReason::MissingHeader`] sem o cabeçalho;
/// [`UnauthenticatedReason::MalformedToken`] para outro esquema ou token fora do formato.
///
/// # Examples
///
/// ```
/// use axum::http::{HeaderMap, HeaderValue};
/// use daidalos_server::auth::bearer_token;
///
/// let mut headers = HeaderMap::new();
/// let token = "ab".repeat(32);
/// headers.insert("authorization", HeaderValue::from_str(&format!("Bearer {token}"))?);
/// assert_eq!(bearer_token(&headers).map(|parsed| parsed.as_str().to_owned()), Ok(token));
/// # Ok::<(), axum::http::header::InvalidHeaderValue>(())
/// ```
pub fn bearer_token(headers: &HeaderMap) -> Result<SessionToken, UnauthenticatedReason> {
    let header = headers
        .get(AUTHORIZATION)
        .ok_or(UnauthenticatedReason::MissingHeader)?;
    let token = header
        .to_str()
        .ok()
        .and_then(|value| value.strip_prefix(BEARER_PREFIX))
        .ok_or(UnauthenticatedReason::MalformedToken)?;
    SessionToken::parse(token.trim()).map_err(|_| UnauthenticatedReason::MalformedToken)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers_with(authorization: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, HeaderValue::from_str(authorization).unwrap());
        headers
    }

    #[test]
    fn missing_header_is_missing() {
        let reason = bearer_token(&HeaderMap::new()).unwrap_err();

        assert_eq!(reason, UnauthenticatedReason::MissingHeader);
    }

    #[test]
    fn other_scheme_or_short_token_is_malformed() {
        let token = "a".repeat(64);
        for value in [format!("Basic {token}"), "Bearer abc".into(), token.clone()] {
            let reason = bearer_token(&headers_with(&value)).unwrap_err();
            assert_eq!(reason, UnauthenticatedReason::MalformedToken, "{value}");
        }
    }

    #[test]
    fn bearer_with_64_hex_is_the_token() {
        let token = "0123456789abcdef".repeat(4);

        let parsed = bearer_token(&headers_with(&format!("Bearer {token}"))).unwrap();

        assert_eq!(parsed.as_str(), token);
    }
}
