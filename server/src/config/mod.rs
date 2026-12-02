//! Configuração do server lida do ambiente: o único lugar que toca `std::env`.

mod dotenv_file;
mod initial_admin;

use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};

pub use dotenv_file::LayeredEnv;
pub use initial_admin::InitialAdmin;

const DATABASE_URL_VAR: &str = "DATABASE_URL";
const BIND_ADDR_VAR: &str = "DAIDALOS_BIND_ADDR";
const LOG_FILTER_VAR: &str = "RUST_LOG";
const DEFAULT_BIND_PORT: u16 = 8790;
const DEFAULT_LOG_FILTER: &str = "info";

/// De onde a configuração lê as variáveis; os testes trocam o processo por um fake.
///
/// # Examples
///
/// ```
/// use daidalos_server::config::{EnvSource, ProcessEnv};
///
/// let missing = ProcessEnv.var("DAIDALOS_VARIAVEL_QUE_NAO_EXISTE");
/// assert_eq!(missing, None);
/// ```
pub trait EnvSource {
    /// O valor da variável `name`, ou `None` quando ela não existe.
    fn var(&self, name: &str) -> Option<String>;
}

/// As variáveis de ambiente do processo.
///
/// # Examples
///
/// ```
/// use daidalos_server::config::{ProcessEnv, ServerConfig};
///
/// // Sem DATABASE_URL no ambiente a leitura recusa, citando a variável.
/// if std::env::var_os("DATABASE_URL").is_none() {
///     assert!(ServerConfig::from_env(&ProcessEnv).is_err());
/// }
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessEnv;

impl EnvSource for ProcessEnv {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}

/// A configuração validada com que o server sobe.
///
/// # Examples
///
/// ```
/// use daidalos_server::config::{EnvSource, ServerConfig};
///
/// struct OnlyDatabase;
/// impl EnvSource for OnlyDatabase {
///     fn var(&self, name: &str) -> Option<String> {
///         (name == "DATABASE_URL").then(|| "postgres://localhost/daidalos".to_owned())
///     }
/// }
///
/// let config = ServerConfig::from_env(&OnlyDatabase)?;
/// assert_eq!(config.bind_addr.to_string(), "127.0.0.1:8790");
/// assert_eq!(config.log_filter.as_str(), "info");
/// # Ok::<(), daidalos_server::config::ConfigError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    /// Conexão do Postgres (`DATABASE_URL`).
    pub database_url: DatabaseUrl,
    /// Endereço em que a API escuta (`DAIDALOS_BIND_ADDR`, padrão `127.0.0.1:8790`).
    pub bind_addr: SocketAddr,
    /// Filtro do `tracing` (`RUST_LOG`, padrão `info`).
    pub log_filter: LogFilter,
    /// Conta admin criada no boot quando o nome ainda não existe
    /// (`DAIDALOS_ADMIN_USERNAME` + `DAIDALOS_ADMIN_PASSWORD`, opcionais).
    pub initial_admin: Option<InitialAdmin>,
}

impl ServerConfig {
    /// Lê e valida `DATABASE_URL`, `DAIDALOS_BIND_ADDR`, `RUST_LOG` e a conta
    /// admin inicial.
    ///
    /// # Errors
    ///
    /// [`ConfigError`] citando a variável e o valor recusado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_server::config::{ConfigError, EnvSource, ServerConfig};
    ///
    /// struct Empty;
    /// impl EnvSource for Empty {
    ///     fn var(&self, _name: &str) -> Option<String> {
    ///         None
    ///     }
    /// }
    ///
    /// let refused = ServerConfig::from_env(&Empty);
    /// assert_eq!(refused, Err(ConfigError::Missing { name: "DATABASE_URL" }));
    /// ```
    pub fn from_env(env: &impl EnvSource) -> Result<Self, ConfigError> {
        let database_url = env.var(DATABASE_URL_VAR).ok_or(ConfigError::Missing {
            name: DATABASE_URL_VAR,
        })?;
        Ok(Self {
            database_url: DatabaseUrl::try_from(database_url)?,
            bind_addr: parse_bind_addr(env.var(BIND_ADDR_VAR))?,
            log_filter: LogFilter::from_var(env.var(LOG_FILTER_VAR)),
            initial_admin: InitialAdmin::from_env(env)?,
        })
    }
}

fn parse_bind_addr(value: Option<String>) -> Result<SocketAddr, ConfigError> {
    let Some(value) = value else {
        return Ok(SocketAddr::from((Ipv4Addr::LOCALHOST, DEFAULT_BIND_PORT)));
    };
    value
        .parse()
        .map_err(|_| ConfigError::InvalidBindAddr { value })
}

/// URL de conexão do Postgres (`postgres://` ou `postgresql://`).
///
/// O `Debug` esconde a senha, para a config poder ir ao log.
///
/// # Examples
///
/// ```
/// use daidalos_server::config::DatabaseUrl;
///
/// let url = DatabaseUrl::try_from("postgres://daidalos:segredo@localhost/daidalos".to_owned())?;
/// assert_eq!(url.redacted(), "postgres://daidalos:***@localhost/daidalos");
/// assert!(DatabaseUrl::try_from("mysql://localhost/db".to_owned()).is_err());
/// # Ok::<(), daidalos_server::config::ConfigError>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct DatabaseUrl(String);

impl DatabaseUrl {
    /// A URL completa, com a senha, para abrir a conexão.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A URL com a senha trocada por `***`, para log e mensagem de erro.
    #[must_use]
    pub fn redacted(&self) -> String {
        redact_password(&self.0)
    }
}

impl TryFrom<String> for DatabaseUrl {
    type Error = ConfigError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.starts_with("postgres://") || value.starts_with("postgresql://") {
            return Ok(Self(value));
        }
        Err(ConfigError::InvalidDatabaseUrl {
            value: redact_password(&value),
        })
    }
}

impl fmt::Debug for DatabaseUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("DatabaseUrl")
            .field(&self.redacted())
            .finish()
    }
}

fn redact_password(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let authority_end = rest.find('/').unwrap_or(rest.len());
    let Some(at) = rest[..authority_end].rfind('@') else {
        return url.to_owned();
    };
    let Some((user, _password)) = rest[..at].split_once(':') else {
        return url.to_owned();
    };
    format!("{scheme}://{user}:***{}", &rest[at..])
}

/// Filtro do `tracing` (sintaxe do `RUST_LOG`), validado pelo subscriber ao subir.
///
/// # Examples
///
/// ```
/// use daidalos_server::config::LogFilter;
///
/// assert_eq!(LogFilter::from_var(None).as_str(), "info");
/// assert_eq!(LogFilter::from_var(Some("debug".to_owned())).as_str(), "debug");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogFilter(String);

impl LogFilter {
    /// O filtro lido, ou `info` quando a variável não existe.
    #[must_use]
    pub fn from_var(value: Option<String>) -> Self {
        Self(value.unwrap_or_else(|| DEFAULT_LOG_FILTER.to_owned()))
    }

    /// O texto do filtro.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Configuração recusada: cita a variável, o valor e a forma esperada.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// Variável obrigatória ausente.
    #[error("env var {name} is required and missing")]
    Missing {
        /// Nome da variável.
        name: &'static str,
    },
    /// `DATABASE_URL` sem o esquema do Postgres.
    #[error(
        "DATABASE_URL must start with postgres:// or postgresql:// (postgres://user:password@host:port/database), got {value}"
    )]
    InvalidDatabaseUrl {
        /// O valor recebido, com a senha trocada por `***`.
        value: String,
    },
    /// `DAIDALOS_BIND_ADDR` que não é `ip:porta`.
    #[error("DAIDALOS_BIND_ADDR must be ip:port (like 127.0.0.1:8790), got {value}")]
    InvalidBindAddr {
        /// O valor recebido.
        value: String,
    },
    /// Só uma das duas variáveis da conta admin inicial.
    #[error(
        "{present} is set but {missing} is missing: set both (or neither) for the initial admin"
    )]
    IncompleteInitialAdmin {
        /// A variável que falta.
        missing: &'static str,
        /// A variável que veio.
        present: &'static str,
    },
    /// `.env` que existe mas não abre ou tem linha fora de `NOME=valor`.
    #[error("{path} must hold NAME=value lines: {reason}")]
    InvalidDotenv {
        /// Caminho do arquivo.
        path: String,
        /// O motivo, sem o texto da linha.
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    struct FakeEnv(BTreeMap<&'static str, String>);

    impl FakeEnv {
        fn with(vars: &[(&'static str, &str)]) -> Self {
            Self(
                vars.iter()
                    .map(|(name, value)| (*name, (*value).to_owned()))
                    .collect(),
            )
        }
    }

    impl EnvSource for FakeEnv {
        fn var(&self, name: &str) -> Option<String> {
            self.0.get(name).cloned()
        }
    }

    const URL: &str = "postgres://daidalos:daidalos@localhost:5432/daidalos";

    #[test]
    fn every_var_present_is_read_into_the_config() {
        let env = FakeEnv::with(&[
            (DATABASE_URL_VAR, URL),
            (BIND_ADDR_VAR, "0.0.0.0:9090"),
            (LOG_FILTER_VAR, "debug,daidalos_server=trace"),
        ]);
        let config = ServerConfig::from_env(&env).unwrap();
        assert_eq!(config.database_url.as_str(), URL);
        assert_eq!(config.bind_addr, "0.0.0.0:9090".parse().unwrap());
        assert_eq!(config.log_filter.as_str(), "debug,daidalos_server=trace");
    }

    #[test]
    fn missing_bind_addr_defaults_to_localhost_8790_not_the_dx_port() {
        let config = ServerConfig::from_env(&FakeEnv::with(&[(DATABASE_URL_VAR, URL)])).unwrap();
        assert_eq!(config.bind_addr, "127.0.0.1:8790".parse().unwrap());
    }

    #[test]
    fn initial_admin_is_read_into_the_config() {
        let env = FakeEnv::with(&[
            (DATABASE_URL_VAR, URL),
            ("DAIDALOS_ADMIN_USERNAME", "mestre"),
            ("DAIDALOS_ADMIN_PASSWORD", "labirinto"),
        ]);
        let config = ServerConfig::from_env(&env).unwrap();
        let admin = config.initial_admin.unwrap();
        assert_eq!(admin.username(), "mestre");
        assert_eq!(admin.password(), "labirinto");
    }

    #[test]
    fn half_an_initial_admin_refuses_the_config() {
        let env = FakeEnv::with(&[
            (DATABASE_URL_VAR, URL),
            ("DAIDALOS_ADMIN_USERNAME", "mestre"),
        ]);
        let error = ServerConfig::from_env(&env).unwrap_err();
        assert!(
            matches!(error, ConfigError::IncompleteInitialAdmin { .. }),
            "{error}"
        );
    }

    #[test]
    fn missing_rust_log_defaults_to_info() {
        let config = ServerConfig::from_env(&FakeEnv::with(&[(DATABASE_URL_VAR, URL)])).unwrap();
        assert_eq!(config.log_filter.as_str(), "info");
    }

    #[test]
    fn missing_database_url_names_the_var() {
        let error = ServerConfig::from_env(&FakeEnv::with(&[])).unwrap_err();
        assert_eq!(
            error,
            ConfigError::Missing {
                name: "DATABASE_URL"
            }
        );
        assert!(error.to_string().contains("DATABASE_URL"));
    }

    #[test]
    fn database_url_without_postgres_scheme_cites_the_redacted_value() {
        let env = FakeEnv::with(&[(DATABASE_URL_VAR, "mysql://root:hunter2@db:3306/app")]);
        let message = ServerConfig::from_env(&env).unwrap_err().to_string();
        assert!(
            message.contains("mysql://root:***@db:3306/app"),
            "{message}"
        );
        assert!(!message.contains("hunter2"), "{message}");
        assert!(message.contains("postgres://"), "{message}");
    }

    #[test]
    fn postgresql_scheme_is_accepted() {
        let url = DatabaseUrl::try_from("postgresql://localhost/daidalos".to_owned());
        assert!(url.is_ok());
    }

    #[test]
    fn bind_addr_without_port_cites_the_value_and_the_shape() {
        let env = FakeEnv::with(&[(DATABASE_URL_VAR, URL), (BIND_ADDR_VAR, "localhost")]);
        let error = ServerConfig::from_env(&env).unwrap_err();
        assert_eq!(
            error,
            ConfigError::InvalidBindAddr {
                value: "localhost".to_owned()
            }
        );
        assert!(error.to_string().contains("ip:port"));
    }

    #[test]
    fn debug_of_database_url_hides_the_password() {
        let url = DatabaseUrl::try_from(URL.to_owned()).unwrap();
        assert_eq!(
            format!("{url:?}"),
            "DatabaseUrl(\"postgres://daidalos:***@localhost:5432/daidalos\")"
        );
    }

    #[test]
    fn url_without_password_is_left_untouched() {
        assert_eq!(
            redact_password("postgres://localhost/db"),
            "postgres://localhost/db"
        );
        assert_eq!(
            redact_password("postgres://user@host/db"),
            "postgres://user@host/db"
        );
        assert_eq!(redact_password("not a url"), "not a url");
    }
}
