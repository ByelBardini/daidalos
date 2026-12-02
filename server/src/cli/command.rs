//! Os argumentos da linha de comando: subir a API ou criar uma conta.

const USAGE: &str = "uso: daidalos-server [user create <usuário> [--admin]]";

/// O que o binário faz com os argumentos que recebeu (sem o nome do programa).
///
/// # Examples
///
/// ```
/// use daidalos_server::cli::CliCommand;
///
/// let args = ["user", "create", "mestre", "--admin"].map(String::from);
/// assert_eq!(
///     CliCommand::parse(&args)?,
///     CliCommand::CreateUser { username: "mestre".into(), admin: true }
/// );
/// assert_eq!(CliCommand::parse(&[])?, CliCommand::Serve);
/// # Ok::<(), daidalos_server::cli::CliUsageError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    /// Sem argumentos: sobe a API.
    Serve,
    /// `user create <usuário> [--admin]`.
    CreateUser {
        /// O nome como foi digitado (o domínio valida).
        username: String,
        /// `true` com `--admin`.
        admin: bool,
    },
}

impl CliCommand {
    /// Lê os argumentos.
    ///
    /// # Errors
    ///
    /// [`CliUsageError`] citando o que veio, para qualquer outra combinação.
    pub fn parse(args: &[String]) -> Result<Self, CliUsageError> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words.as_slice() {
            [] => Ok(Self::Serve),
            ["user", "create", username] => Ok(Self::create_user(username, false)),
            ["user", "create", username, "--admin"] => Ok(Self::create_user(username, true)),
            _ => Err(CliUsageError {
                got: words.join(" "),
            }),
        }
    }

    fn create_user(username: &str, admin: bool) -> Self {
        Self::CreateUser {
            username: username.to_owned(),
            admin,
        }
    }
}

/// Argumentos que não formam comando; o binário sai com código 2.
///
/// # Examples
///
/// ```
/// use daidalos_server::cli::CliUsageError;
///
/// let error = CliUsageError { got: "user delete".into() };
/// assert!(error.to_string().contains("\"user delete\""));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("comando desconhecido {got:?}; {USAGE}")]
pub struct CliUsageError {
    /// Os argumentos como vieram, separados por espaço.
    pub got: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(words: &[&str]) -> Result<CliCommand, CliUsageError> {
        let args: Vec<String> = words.iter().map(|&word| word.to_owned()).collect();
        CliCommand::parse(&args)
    }

    #[test]
    fn no_arguments_serves_the_api() {
        assert_eq!(parse(&[]), Ok(CliCommand::Serve));
    }

    #[test]
    fn user_create_with_admin_flag() {
        assert_eq!(
            parse(&["user", "create", "mestre", "--admin"]),
            Ok(CliCommand::CreateUser {
                username: "mestre".into(),
                admin: true
            })
        );
    }

    #[test]
    fn user_create_without_flag_is_a_common_user() {
        assert_eq!(
            parse(&["user", "create", "jogador"]),
            Ok(CliCommand::CreateUser {
                username: "jogador".into(),
                admin: false
            })
        );
    }

    #[test]
    fn unknown_subcommand_is_refused_citing_it_and_the_usage() {
        let error = parse(&["user", "delete"]).unwrap_err();

        assert_eq!(error.got, "user delete");
        assert!(error.to_string().contains("\"user delete\""), "{error}");
        assert!(error.to_string().contains(USAGE), "{error}");
    }

    #[test]
    fn user_create_without_username_is_refused() {
        assert!(parse(&["user", "create"]).is_err());
    }

    #[test]
    fn unknown_flag_is_refused() {
        assert!(parse(&["user", "create", "mestre", "--root"]).is_err());
    }
}
