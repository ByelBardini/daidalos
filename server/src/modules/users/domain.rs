//! Regras da conta: a forma do nome e da senha, e o papel como texto do banco.

use std::fmt;

use daidalos_api::auth::UserRole;
use uuid::Uuid;

use super::error::UsersError;
use crate::ports::PasswordHash;

const USERNAME_MIN_CHARS: usize = 3;
const USERNAME_MAX_CHARS: usize = 32;
const PASSWORD_MIN_CHARS: usize = 8;
const PASSWORD_MAX_CHARS: usize = 256;
const ROLE_ADMIN: &str = "admin";
const ROLE_USER: &str = "user";

/// Nome de login: 3..=32 caracteres `[a-z0-9._-]`, começando por letra ou
/// dígito, guardado em minúsculas (`Mestre` e `mestre` são a mesma conta).
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::users::Username;
///
/// let username = Username::try_from("Mestre")?;
/// assert_eq!(username.as_str(), "mestre");
/// assert!(Username::try_from("_mestre").is_err());
/// # Ok::<(), daidalos_server::modules::users::UsersError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Username(String);

impl Username {
    /// O nome em minúsculas, como fica no banco.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for Username {
    type Error = UsersError;

    fn try_from(raw: &str) -> Result<Self, Self::Error> {
        let lowered = raw.to_lowercase();
        if !is_valid_username(&lowered) {
            return Err(UsersError::InvalidUsername {
                username: raw.to_owned(),
                length: raw.chars().count(),
            });
        }
        Ok(Self(lowered))
    }
}

impl fmt::Display for Username {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

fn is_valid_username(lowered: &str) -> bool {
    let length = lowered.chars().count();
    let starts_alphanumeric = lowered
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit());
    (USERNAME_MIN_CHARS..=USERNAME_MAX_CHARS).contains(&length)
        && starts_alphanumeric
        && lowered.chars().all(is_username_char)
}

fn is_username_char(character: char) -> bool {
    character.is_ascii_lowercase() || character.is_ascii_digit() || "._-".contains(character)
}

/// Senha nova de uma conta: 8..=256 caracteres. O `Debug` nunca mostra o texto.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::users::NewPassword;
///
/// let password = NewPassword::try_from("labirinto".to_owned())?;
/// assert_eq!(format!("{password:?}"), "NewPassword(***)");
/// assert!(NewPassword::try_from("curta".to_owned()).is_err());
/// # Ok::<(), daidalos_server::modules::users::UsersError>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct NewPassword(String);

impl NewPassword {
    /// O texto da senha, para o hash.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for NewPassword {
    type Error = UsersError;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        let length = raw.chars().count();
        if !(PASSWORD_MIN_CHARS..=PASSWORD_MAX_CHARS).contains(&length) {
            return Err(UsersError::InvalidPassword { length });
        }
        Ok(Self(raw))
    }
}

impl fmt::Debug for NewPassword {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NewPassword(***)")
    }
}

/// Uma conta gravada.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::UserRole;
/// use daidalos_server::modules::users::{User, Username};
/// use daidalos_server::ports::PasswordHash;
/// use uuid::Uuid;
///
/// let user = User {
///     id: Uuid::from_u128(1),
///     username: Username::try_from("mestre")?,
///     password_hash: PasswordHash::new("$argon2id$..."),
///     role: UserRole::Admin,
/// };
/// assert_eq!(user.username.as_str(), "mestre");
/// # Ok::<(), daidalos_server::modules::users::UsersError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    /// Id gerado pelo server (UUID v7).
    pub id: Uuid,
    /// Nome em minúsculas.
    pub username: Username,
    /// Hash da senha (PHC).
    pub password_hash: PasswordHash,
    /// Papel da conta.
    pub role: UserRole,
}

/// O papel como o banco guarda (`'admin'`, `'user'`), igual ao serde do `daidalos-api`.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::UserRole;
/// use daidalos_server::modules::users::role_label;
///
/// assert_eq!(role_label(UserRole::Admin), "admin");
/// ```
#[must_use]
pub fn role_label(role: UserRole) -> &'static str {
    match role {
        UserRole::Admin => ROLE_ADMIN,
        UserRole::User => ROLE_USER,
    }
}

/// O papel a partir do texto do banco; `None` para qualquer outro texto.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::UserRole;
/// use daidalos_server::modules::users::parse_role;
///
/// assert_eq!(parse_role("user"), Some(UserRole::User));
/// assert_eq!(parse_role("owner"), None);
/// ```
#[must_use]
pub fn parse_role(label: &str) -> Option<UserRole> {
    match label {
        ROLE_ADMIN => Some(UserRole::Admin),
        ROLE_USER => Some(UserRole::User),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_is_stored_lowercase() {
        let username = Username::try_from("Mestre").unwrap();

        assert_eq!(username.as_str(), "mestre");
    }

    #[test]
    fn username_accepts_dot_underscore_and_dash_after_the_first_char() {
        assert!(Username::try_from("9.mes_tre-x").is_ok());
    }

    #[test]
    fn username_of_two_chars_is_refused_citing_the_length() {
        let error = Username::try_from("me").unwrap_err();

        assert!(
            matches!(&error, UsersError::InvalidUsername { username, length: 2 } if username == "me"),
            "{error:?}"
        );
        assert!(error.to_string().contains("(2 chars)"), "{error}");
    }

    #[test]
    fn username_of_33_chars_is_refused_citing_the_length() {
        let error = Username::try_from("a".repeat(33).as_str()).unwrap_err();

        assert!(error.to_string().contains("(33 chars)"), "{error}");
    }

    #[test]
    fn username_of_32_chars_is_accepted() {
        assert!(Username::try_from("a".repeat(32).as_str()).is_ok());
    }

    #[test]
    fn username_starting_with_underscore_is_refused_citing_the_value() {
        let error = Username::try_from("_mestre").unwrap_err();

        assert!(error.to_string().contains("\"_mestre\""), "{error}");
    }

    #[test]
    fn username_with_a_space_is_refused_citing_the_value() {
        let error = Username::try_from("mes tre").unwrap_err();

        assert!(error.to_string().contains("\"mes tre\""), "{error}");
    }

    #[test]
    fn username_with_an_accent_is_refused() {
        assert!(Username::try_from("dédalo").is_err());
    }

    #[test]
    fn password_of_7_chars_is_refused_without_citing_it() {
        let error = NewPassword::try_from("1234567".to_owned()).unwrap_err();

        assert!(
            matches!(error, UsersError::InvalidPassword { length: 7 }),
            "{error:?}"
        );
        assert!(!error.to_string().contains("1234567"), "{error}");
    }

    #[test]
    fn password_of_8_chars_is_accepted() {
        let password = NewPassword::try_from("12345678".to_owned()).unwrap();

        assert_eq!(password.expose(), "12345678");
    }

    #[test]
    fn password_of_257_chars_is_refused() {
        assert!(NewPassword::try_from("a".repeat(257)).is_err());
    }

    #[test]
    fn role_label_round_trips_through_parse_role() {
        for role in [UserRole::Admin, UserRole::User] {
            assert_eq!(parse_role(role_label(role)), Some(role));
        }
    }
}
