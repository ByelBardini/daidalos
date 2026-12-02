//! Caso de uso das contas: criar (pela CLI) com nome e senha validados.

use std::sync::Arc;

use daidalos_api::auth::UserRole;

use super::domain::{NewPassword, User, Username};
use super::error::UsersError;
use super::repository::UserRepository;
use crate::ports::{IdGenerator, PasswordHasher};

/// Cria contas: valida no domínio, faz o hash pela porta, gera o id e grava.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_api::auth::UserRole;
/// use daidalos_server::infrastructure::{Argon2PasswordHasher, UuidV7Generator};
/// use daidalos_server::modules::users::{PgUserRepository, UsersService};
///
/// # async fn create(pool: sqlx::PgPool) -> Result<(), daidalos_server::modules::users::UsersError> {
/// let service = UsersService::new(
///     Arc::new(PgUserRepository::new(pool)),
///     Arc::new(Argon2PasswordHasher),
///     Arc::new(UuidV7Generator),
/// );
/// let user = service.create("Mestre", "labirinto".to_owned(), UserRole::Admin).await?;
/// assert_eq!(user.username.as_str(), "mestre");
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct UsersService {
    users: Arc<dyn UserRepository>,
    hasher: Arc<dyn PasswordHasher>,
    ids: Arc<dyn IdGenerator>,
}

impl UsersService {
    /// O serviço sobre o repositório e as portas dadas.
    #[must_use]
    pub fn new(
        users: Arc<dyn UserRepository>,
        hasher: Arc<dyn PasswordHasher>,
        ids: Arc<dyn IdGenerator>,
    ) -> Self {
        Self { users, hasher, ids }
    }

    /// Cria a conta e devolve o que foi gravado.
    ///
    /// # Errors
    ///
    /// [`UsersError::InvalidUsername`] e [`UsersError::InvalidPassword`] antes de
    /// gravar; [`UsersError::Hashing`]; [`UsersError::Repository`] com
    /// `UsernameTaken` quando o nome já existe em qualquer caixa.
    pub async fn create(
        &self,
        username: &str,
        password: String,
        role: UserRole,
    ) -> Result<User, UsersError> {
        let username = Username::try_from(username)?;
        let password = NewPassword::try_from(password)?;
        let user = User {
            id: self.ids.new_id(),
            username,
            password_hash: self.hasher.hash(password.expose())?,
            role,
        };
        self.users.insert(&user).await?;
        Ok(user)
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::modules::users::UserRepositoryError;
    use crate::test_support::{InMemoryUserRepository, PlainPasswordHasher, SequentialIds};

    fn service_over(users: Arc<InMemoryUserRepository>) -> UsersService {
        UsersService::new(
            users,
            Arc::new(PlainPasswordHasher),
            Arc::new(SequentialIds::default()),
        )
    }

    #[tokio::test]
    async fn create_uses_the_generated_id_and_the_hasher() {
        let users = Arc::new(InMemoryUserRepository::default());

        let user = service_over(Arc::clone(&users))
            .create("Mestre", "labirinto".into(), UserRole::Admin)
            .await
            .unwrap();

        assert_eq!(user.id, Uuid::from_u128(1));
        assert_eq!(user.username.as_str(), "mestre");
        assert_eq!(user.password_hash.as_str(), "plain$labirinto");
        assert_eq!(user.role, UserRole::Admin);
        assert_eq!(users.find_by_username("MESTRE").await.unwrap(), Some(user));
    }

    #[tokio::test]
    async fn create_refuses_a_repeated_username_in_any_case() {
        let service = service_over(Arc::new(InMemoryUserRepository::default()));
        service
            .create("mestre", "labirinto".into(), UserRole::User)
            .await
            .unwrap();

        let error = service
            .create("Mestre", "minotauro".into(), UserRole::User)
            .await
            .unwrap_err();

        assert!(
            matches!(
                &error,
                UsersError::Repository(UserRepositoryError::UsernameTaken { username })
                    if username == "mestre"
            ),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn create_with_a_short_password_stores_nothing() {
        let users = Arc::new(InMemoryUserRepository::default());

        let error = service_over(Arc::clone(&users))
            .create("mestre", "curta".into(), UserRole::User)
            .await
            .unwrap_err();

        assert!(
            matches!(error, UsersError::InvalidPassword { length: 5 }),
            "{error:?}"
        );
        assert_eq!(users.find_by_username("mestre").await.unwrap(), None);
    }
}
