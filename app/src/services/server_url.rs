//! O endereço do server, fixado no build.
//!
//! O valor só vai para o `tracing`: nunca para texto de interface nem para
//! mensagem mostrada ao usuário (decisão do plano de login).

use std::fmt;

const DEFAULT_SERVER_URL: &str = "http://127.0.0.1:8790";
const ACCEPTED_SCHEMES: [&str; 2] = ["http://", "https://"];

/// Endereço base do server: `http://` ou `https://`, com host e sem barra no fim.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::ServerUrl;
///
/// let url = ServerUrl::parse("https://mapas.exemplo.com").unwrap();
/// assert_eq!(url.endpoint("/me"), "https://mapas.exemplo.com/me");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerUrl(String);

/// Endereço do server fora da forma `http(s)://host[:porta]` sem barra no fim.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("server url must be http(s)://host[:port] without trailing slash or spaces, got {value:?}")]
pub struct ServerUrlError {
    /// O texto recusado.
    pub value: String,
}

impl ServerUrl {
    /// O endereço lido no build por `DAIDALOS_SERVER_URL`, ou `http://127.0.0.1:8790`.
    ///
    /// # Errors
    ///
    /// [`ServerUrlError`] quando a variável do build tem forma errada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::ServerUrl;
    ///
    /// assert!(ServerUrl::from_build().is_ok());
    /// ```
    pub fn from_build() -> Result<Self, ServerUrlError> {
        Self::parse(option_env!("DAIDALOS_SERVER_URL").unwrap_or(DEFAULT_SERVER_URL))
    }

    /// Valida o texto do endereço.
    ///
    /// # Errors
    ///
    /// [`ServerUrlError`] citando o texto quando o esquema não é `http://` ou
    /// `https://`, falta o host, há espaço ou a barra final.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::ServerUrl;
    ///
    /// assert!(ServerUrl::parse("http://127.0.0.1:8790").is_ok());
    /// assert!(ServerUrl::parse("http://127.0.0.1:8790/").is_err());
    /// ```
    pub fn parse(value: &str) -> Result<Self, ServerUrlError> {
        let refused = || ServerUrlError {
            value: value.to_owned(),
        };
        let host = ACCEPTED_SCHEMES
            .iter()
            .find_map(|scheme| value.strip_prefix(scheme))
            .ok_or_else(refused)?;
        if host.is_empty() || host.ends_with('/') || value.contains(char::is_whitespace) {
            return Err(refused());
        }
        Ok(Self(value.to_owned()))
    }

    /// O endereço completo de um caminho do server (`path` começa por `/`).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::ServerUrl;
    ///
    /// let url = ServerUrl::parse("http://127.0.0.1:8790").unwrap();
    /// assert_eq!(url.endpoint("/auth/login"), "http://127.0.0.1:8790/auth/login");
    /// ```
    #[must_use]
    pub fn endpoint(&self, path: &str) -> String {
        format!("{}{path}", self.0)
    }
}

impl fmt::Display for ServerUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_refuses_other_scheme_citing_value() {
        let error = ServerUrl::parse("ftp://x").unwrap_err();
        assert_eq!(error.value, "ftp://x");
        assert!(error.to_string().contains("\"ftp://x\""));
    }

    #[test]
    fn parse_refuses_trailing_slash() {
        assert_eq!(
            ServerUrl::parse("http://x/").unwrap_err().value,
            "http://x/"
        );
    }

    #[test]
    fn parse_refuses_missing_host_and_spaces() {
        assert!(ServerUrl::parse("https://").is_err());
        assert!(ServerUrl::parse("http://a b").is_err());
        assert!(ServerUrl::parse(" http://x").is_err());
    }

    #[test]
    fn parse_accepts_http_and_https() {
        assert!(ServerUrl::parse("http://127.0.0.1:8790").is_ok());
        assert!(ServerUrl::parse("https://mapas.exemplo.com").is_ok());
    }

    #[test]
    fn default_is_local_server() {
        let url = ServerUrl::parse(DEFAULT_SERVER_URL).unwrap();
        assert_eq!(url.to_string(), "http://127.0.0.1:8790");
    }

    // Regressão: com o padrão em 8080, o login caía no dev server do `dx serve`
    // (que escuta na 8080) e o app mostrava "Algo deu errado do nosso lado".
    #[test]
    fn default_never_points_at_the_dx_dev_server_port() {
        assert!(
            !DEFAULT_SERVER_URL.ends_with(":8080"),
            "{DEFAULT_SERVER_URL}"
        );
    }

    #[test]
    fn from_build_without_variable_uses_default() {
        if option_env!("DAIDALOS_SERVER_URL").is_none() {
            assert_eq!(
                ServerUrl::from_build().unwrap().to_string(),
                "http://127.0.0.1:8790"
            );
        }
    }

    #[test]
    fn endpoint_joins_path() {
        let url = ServerUrl::parse("http://x:1").unwrap();
        assert_eq!(url.endpoint("/me"), "http://x:1/me");
    }
}
