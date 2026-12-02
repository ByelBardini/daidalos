//! `user create <usuário> [--admin]`: pede a senha duas vezes e grava a conta.

use std::io::{self, Write};
use std::sync::Arc;

use daidalos_api::auth::UserRole;

use super::password_prompt::PasswordPrompt;
use crate::config::DatabaseUrl;
use crate::database::{self, DatabaseError};
use crate::infrastructure::{Argon2PasswordHasher, UuidV7Generator};
use crate::modules::users::{PgUserRepository, User, UsersError, UsersService, role_label};

const PASSWORD_LABEL: &str = "senha: ";
const CONFIRMATION_LABEL: &str = "confirme a senha: ";

/// A conta a criar, como veio da linha de comando.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::UserRole;
/// use daidalos_server::cli::NewAccount;
///
/// let account = NewAccount::from_flag("mestre", true);
/// assert_eq!(account.role, UserRole::Admin);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAccount {
    /// O nome como foi digitado.
    pub username: String,
    /// `Admin` com `--admin`, senão `User`.
    pub role: UserRole,
}

impl NewAccount {
    /// A conta a partir do nome e da presença do `--admin`.
    #[must_use]
    pub fn from_flag(username: &str, admin: bool) -> Self {
        let role = if admin {
            UserRole::Admin
        } else {
            UserRole::User
        };
        Self {
            username: username.to_owned(),
            role,
        }
    }
}

/// Por que o `user create` não criou a conta.
///
/// # Examples
///
/// ```
/// use daidalos_server::cli::CreateUserError;
///
/// assert_eq!(CreateUserError::PasswordMismatch.to_string(), "as senhas não conferem");
/// ```
#[derive(Debug, thiserror::Error)]
pub enum CreateUserError {
    /// A confirmação não é igual à senha; nada foi gravado.
    #[error("as senhas não conferem")]
    PasswordMismatch,
    /// O terminal não entregou a senha.
    #[error("não foi possível ler a senha: {0}")]
    Prompt(#[source] io::Error),
    /// O stdout recusou a mensagem de sucesso.
    #[error("não foi possível escrever no terminal: {0}")]
    Output(#[source] io::Error),
    /// Nome, senha ou gravação recusados.
    #[error(transparent)]
    Users(#[from] UsersError),
    /// O banco não conectou ou não migrou.
    #[error(transparent)]
    Database(#[from] DatabaseError),
}

/// Conecta, migra e cria a conta com os adaptadores reais (argon2, UUID v7).
///
/// # Errors
///
/// [`CreateUserError`] de qualquer etapa; a conta só existe quando é `Ok`.
///
/// # Examples
///
/// ```no_run
/// use daidalos_server::cli::{NewAccount, TerminalPasswordPrompt, run_create_user};
/// use daidalos_server::config::DatabaseUrl;
///
/// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
/// let url = DatabaseUrl::try_from("postgres://daidalos:daidalos@localhost:5432/daidalos".to_owned())?;
/// let account = NewAccount::from_flag("mestre", true);
/// run_create_user(&url, &account, &TerminalPasswordPrompt, &mut std::io::stdout()).await?;
/// # Ok(())
/// # }
/// ```
pub async fn run_create_user(
    database_url: &DatabaseUrl,
    account: &NewAccount,
    prompt: &dyn PasswordPrompt,
    out: &mut dyn Write,
) -> Result<User, CreateUserError> {
    let pool = database::connect(database_url).await?;
    database::migrate(&pool).await?;
    let service = UsersService::new(
        Arc::new(PgUserRepository::new(pool)),
        Arc::new(Argon2PasswordHasher),
        Arc::new(UuidV7Generator),
    );
    create_user_with(&service, account, prompt, out).await
}

/// Pede a senha e a confirmação, cria a conta pelo serviço e escreve
/// `usuário "<nome>" criado (<papel>)` em `out`.
///
/// # Errors
///
/// [`CreateUserError::PasswordMismatch`] sem gravar nada quando a confirmação difere.
///
/// # Examples
///
/// ```no_run
/// use daidalos_server::cli::{NewAccount, TerminalPasswordPrompt, create_user_with};
/// use daidalos_server::modules::users::UsersService;
///
/// # async fn run(service: UsersService) -> Result<(), daidalos_server::cli::CreateUserError> {
/// let account = NewAccount::from_flag("mestre", false);
/// create_user_with(&service, &account, &TerminalPasswordPrompt, &mut std::io::stdout()).await?;
/// # Ok(())
/// # }
/// ```
pub async fn create_user_with(
    service: &UsersService,
    account: &NewAccount,
    prompt: &dyn PasswordPrompt,
    out: &mut dyn Write,
) -> Result<User, CreateUserError> {
    let password = ask_confirmed_password(prompt)?;
    let user = service
        .create(&account.username, password, account.role)
        .await?;
    let message = format!(
        "usuário \"{}\" criado ({})",
        user.username,
        role_label(user.role)
    );
    writeln!(out, "{message}").map_err(CreateUserError::Output)?;
    Ok(user)
}

fn ask_confirmed_password(prompt: &dyn PasswordPrompt) -> Result<String, CreateUserError> {
    let password = prompt
        .ask(PASSWORD_LABEL)
        .map_err(CreateUserError::Prompt)?;
    let confirmation = prompt
        .ask(CONFIRMATION_LABEL)
        .map_err(CreateUserError::Prompt)?;
    if password != confirmation {
        return Err(CreateUserError::PasswordMismatch);
    }
    Ok(password)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::users::UserRepository;
    use crate::test_support::{
        InMemoryUserRepository, PlainPasswordHasher, ScriptedPasswordPrompt, SequentialIds,
    };

    fn service_over(users: Arc<InMemoryUserRepository>) -> UsersService {
        UsersService::new(
            users,
            Arc::new(PlainPasswordHasher),
            Arc::new(SequentialIds::default()),
        )
    }

    #[tokio::test]
    async fn matching_passwords_create_the_account_and_report_it() {
        let users = Arc::new(InMemoryUserRepository::default());
        let prompt = ScriptedPasswordPrompt::new(&["labirinto", "labirinto"]);
        let mut out = Vec::new();
        let account = NewAccount::from_flag("Mestre", true);

        let user = create_user_with(
            &service_over(Arc::clone(&users)),
            &account,
            &prompt,
            &mut out,
        )
        .await
        .unwrap();

        assert_eq!(
            String::from_utf8(out).unwrap(),
            "usuário \"mestre\" criado (admin)\n"
        );
        assert_eq!(user.password_hash.as_str(), "plain$labirinto");
        assert!(users.find_by_username("mestre").await.unwrap().is_some());
    }

    #[tokio::test]
    async fn different_passwords_are_refused_and_nothing_is_stored() {
        let users = Arc::new(InMemoryUserRepository::default());
        let prompt = ScriptedPasswordPrompt::new(&["labirinto", "labirintO"]);
        let mut out = Vec::new();
        let account = NewAccount::from_flag("mestre", false);

        let error = create_user_with(
            &service_over(Arc::clone(&users)),
            &account,
            &prompt,
            &mut out,
        )
        .await
        .unwrap_err();

        assert!(
            matches!(error, CreateUserError::PasswordMismatch),
            "{error:?}"
        );
        assert_eq!(error.to_string(), "as senhas não conferem");
        assert_eq!(String::from_utf8(out).unwrap(), "");
        assert_eq!(users.find_by_username("mestre").await.unwrap(), None);
    }

    #[tokio::test]
    async fn invalid_username_is_reported_without_the_password() {
        let prompt = ScriptedPasswordPrompt::new(&["labirinto", "labirinto"]);
        let account = NewAccount::from_flag("_mestre", false);
        let service = service_over(Arc::new(InMemoryUserRepository::default()));

        let error = create_user_with(&service, &account, &prompt, &mut Vec::new())
            .await
            .unwrap_err();

        assert!(error.to_string().contains("\"_mestre\""), "{error}");
        assert!(!error.to_string().contains("labirinto"), "{error}");
    }

    #[test]
    fn admin_flag_picks_the_role() {
        assert_eq!(NewAccount::from_flag("a", true).role, UserRole::Admin);
        assert_eq!(NewAccount::from_flag("a", false).role, UserRole::User);
    }
}
