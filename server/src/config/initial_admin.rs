//! A conta admin que o boot cria quando ainda não existe.

use std::fmt;

use super::{ConfigError, EnvSource};

const USERNAME_VAR: &str = "DAIDALOS_ADMIN_USERNAME";
const PASSWORD_VAR: &str = "DAIDALOS_ADMIN_PASSWORD";

/// Nome e senha da conta admin inicial (`DAIDALOS_ADMIN_USERNAME` e
/// `DAIDALOS_ADMIN_PASSWORD`). O formato é conferido pelo módulo `users` ao criar.
///
/// O `Debug` não mostra a senha.
///
/// # Examples
///
/// ```
/// use daidalos_server::config::{EnvSource, InitialAdmin};
///
/// struct Both;
/// impl EnvSource for Both {
///     fn var(&self, name: &str) -> Option<String> {
///         match name {
///             "DAIDALOS_ADMIN_USERNAME" => Some("mestre".to_owned()),
///             "DAIDALOS_ADMIN_PASSWORD" => Some("labirinto".to_owned()),
///             _ => None,
///         }
///     }
/// }
///
/// let admin = InitialAdmin::from_env(&Both)?.expect("as duas variáveis existem");
/// assert_eq!(admin.username(), "mestre");
/// assert!(!format!("{admin:?}").contains("labirinto"));
/// # Ok::<(), daidalos_server::config::ConfigError>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct InitialAdmin {
    username: String,
    password: String,
}

impl InitialAdmin {
    /// A conta das duas variáveis; nenhuma das duas (ou vazias) é `None`.
    ///
    /// # Errors
    ///
    /// [`ConfigError::IncompleteInitialAdmin`] quando só uma das duas existe.
    pub fn from_env(env: &impl EnvSource) -> Result<Option<Self>, ConfigError> {
        let username = non_empty(env.var(USERNAME_VAR));
        let password = non_empty(env.var(PASSWORD_VAR));
        match (username, password) {
            (None, None) => Ok(None),
            (Some(username), Some(password)) => Ok(Some(Self { username, password })),
            (Some(_), None) => Err(incomplete(PASSWORD_VAR, USERNAME_VAR)),
            (None, Some(_)) => Err(incomplete(USERNAME_VAR, PASSWORD_VAR)),
        }
    }

    /// O nome como está no ambiente.
    #[must_use]
    pub fn username(&self) -> &str {
        &self.username
    }

    /// A senha em texto, só para o hash.
    #[must_use]
    pub fn password(&self) -> &str {
        &self.password
    }
}

impl fmt::Debug for InitialAdmin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InitialAdmin")
            .field("username", &self.username)
            .field("password", &"***")
            .finish()
    }
}

// `${VAR:-}` do compose entrega a variável vazia: vazia vale como ausente.
fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.trim().is_empty())
}

fn incomplete(missing: &'static str, present: &'static str) -> ConfigError {
    ConfigError::IncompleteInitialAdmin { missing, present }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Vars(&'static [(&'static str, &'static str)]);

    impl EnvSource for Vars {
        fn var(&self, name: &str) -> Option<String> {
            self.0
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn both_vars_give_the_account() {
        let env = Vars(&[(USERNAME_VAR, "Mestre"), (PASSWORD_VAR, "labirinto")]);
        let admin = InitialAdmin::from_env(&env).unwrap().unwrap();
        assert_eq!(admin.username(), "Mestre");
        assert_eq!(admin.password(), "labirinto");
    }

    #[test]
    fn neither_var_is_no_account() {
        assert_eq!(InitialAdmin::from_env(&Vars(&[])).unwrap(), None);
    }

    #[test]
    fn empty_vars_count_as_absent() {
        let env = Vars(&[(USERNAME_VAR, ""), (PASSWORD_VAR, "  ")]);
        assert_eq!(InitialAdmin::from_env(&env).unwrap(), None);
    }

    #[test]
    fn only_the_username_names_the_missing_password() {
        let env = Vars(&[(USERNAME_VAR, "mestre")]);
        let error = InitialAdmin::from_env(&env).unwrap_err();
        assert_eq!(error, incomplete(PASSWORD_VAR, USERNAME_VAR));
        assert!(error.to_string().contains("DAIDALOS_ADMIN_PASSWORD"));
    }

    #[test]
    fn only_the_password_names_the_missing_username_without_the_password() {
        let env = Vars(&[(PASSWORD_VAR, "labirinto")]);
        let message = InitialAdmin::from_env(&env).unwrap_err().to_string();
        assert!(message.contains("DAIDALOS_ADMIN_USERNAME"), "{message}");
        assert!(!message.contains("labirinto"), "{message}");
    }

    #[test]
    fn debug_hides_the_password() {
        let env = Vars(&[(USERNAME_VAR, "mestre"), (PASSWORD_VAR, "labirinto")]);
        let admin = InitialAdmin::from_env(&env).unwrap().unwrap();
        assert_eq!(
            format!("{admin:?}"),
            "InitialAdmin { username: \"mestre\", password: \"***\" }"
        );
    }
}
