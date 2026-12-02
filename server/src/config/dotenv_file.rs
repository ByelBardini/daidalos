//! O arquivo `.env` como fonte de variáveis, abaixo das do processo.
//!
//! O arquivo é lido para um mapa em vez de ir para o ambiente do processo:
//! escrever em `std::env` com o runtime do Tokio de pé é corrida entre threads.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use super::{ConfigError, EnvSource};

/// As variáveis de `source` (o processo) e, para as que faltam, as do `.env`.
///
/// # Examples
///
/// ```
/// use daidalos_server::config::{EnvSource, LayeredEnv};
///
/// struct Process;
/// impl EnvSource for Process {
///     fn var(&self, name: &str) -> Option<String> {
///         (name == "RUST_LOG").then(|| "debug".to_owned())
///     }
/// }
///
/// let file = "RUST_LOG=info\nDAIDALOS_BIND_ADDR=0.0.0.0:9090\n";
/// let env = LayeredEnv::from_reader(Process, file.as_bytes())?;
/// assert_eq!(env.var("RUST_LOG").as_deref(), Some("debug"));
/// assert_eq!(env.var("DAIDALOS_BIND_ADDR").as_deref(), Some("0.0.0.0:9090"));
/// # Ok::<(), daidalos_server::config::ConfigError>(())
/// ```
#[derive(Debug, Clone)]
pub struct LayeredEnv<S: EnvSource> {
    source: S,
    file: BTreeMap<String, String>,
}

impl<S: EnvSource> LayeredEnv<S> {
    /// `source` sobre o `.env` em `path`; sem arquivo, só `source`.
    ///
    /// # Errors
    ///
    /// [`ConfigError::InvalidDotenv`] quando o arquivo existe mas não abre ou
    /// tem linha fora do formato `NOME=valor`.
    pub fn from_path(source: S, path: &Path) -> Result<Self, ConfigError> {
        if !path.is_file() {
            return Ok(Self::without_file(source));
        }
        let file = std::fs::File::open(path).map_err(|error| ConfigError::InvalidDotenv {
            path: path.display().to_string(),
            reason: error.to_string(),
        })?;
        Self::read(source, file, &path.display().to_string())
    }

    /// `source` sobre o conteúdo de um `.env` já aberto.
    ///
    /// # Errors
    ///
    /// [`ConfigError::InvalidDotenv`] com a linha fora do formato.
    pub fn from_reader(source: S, reader: impl Read) -> Result<Self, ConfigError> {
        Self::read(source, reader, "<reader>")
    }

    fn without_file(source: S) -> Self {
        Self {
            source,
            file: BTreeMap::new(),
        }
    }

    fn read(source: S, reader: impl Read, origin: &str) -> Result<Self, ConfigError> {
        let file = dotenvy::from_read_iter(reader)
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(|error| ConfigError::InvalidDotenv {
                path: origin.to_owned(),
                reason: describe(&error),
            })?;
        Ok(Self { source, file })
    }
}

impl<S: EnvSource> EnvSource for LayeredEnv<S> {
    fn var(&self, name: &str) -> Option<String> {
        self.source
            .var(name)
            .or_else(|| self.file.get(name).cloned())
    }
}

/// O motivo sem o texto da linha: ela pode ser a de uma senha.
fn describe(error: &dotenvy::Error) -> String {
    match error {
        dotenvy::Error::LineParse(_, index) => {
            format!("a line is not NAME=value (parse stopped at character {index})")
        }
        dotenvy::Error::Io(io_error) => io_error.to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct ProcessWith(&'static [(&'static str, &'static str)]);

    impl EnvSource for ProcessWith {
        fn var(&self, name: &str) -> Option<String> {
            self.0
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn file_fills_what_the_process_does_not_have() {
        let env =
            LayeredEnv::from_reader(ProcessWith(&[]), "DATABASE_URL=postgres://x\n".as_bytes())
                .unwrap();
        assert_eq!(env.var("DATABASE_URL").as_deref(), Some("postgres://x"));
        assert_eq!(env.var("RUST_LOG"), None);
    }

    #[test]
    fn process_wins_over_the_file() {
        let process = ProcessWith(&[("RUST_LOG", "debug")]);
        let env = LayeredEnv::from_reader(process, "RUST_LOG=info\n".as_bytes()).unwrap();
        assert_eq!(env.var("RUST_LOG").as_deref(), Some("debug"));
    }

    #[test]
    fn comments_blank_lines_and_quotes_are_understood() {
        let file = "# conta inicial\n\nDAIDALOS_ADMIN_PASSWORD=\"com espaço\"\n";
        let env = LayeredEnv::from_reader(ProcessWith(&[]), file.as_bytes()).unwrap();
        assert_eq!(
            env.var("DAIDALOS_ADMIN_PASSWORD").as_deref(),
            Some("com espaço")
        );
    }

    #[test]
    fn malformed_line_is_refused_without_quoting_it() {
        let file = "DAIDALOS_ADMIN_PASSWORD segredo-que-vazaria\n";
        let error = LayeredEnv::from_reader(ProcessWith(&[]), file.as_bytes()).unwrap_err();
        let message = error.to_string();
        assert!(
            matches!(error, ConfigError::InvalidDotenv { .. }),
            "{message}"
        );
        assert!(message.contains("NAME=value"), "{message}");
        assert!(!message.contains("segredo-que-vazaria"), "{message}");
    }

    #[test]
    fn missing_file_is_only_the_process() {
        let process = ProcessWith(&[("RUST_LOG", "debug")]);
        let env = LayeredEnv::from_path(process, Path::new("nao-existe/.env")).unwrap();
        assert_eq!(env.var("RUST_LOG").as_deref(), Some("debug"));
        assert_eq!(env.var("DATABASE_URL"), None);
    }
}
