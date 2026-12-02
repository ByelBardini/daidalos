//! Caso de uso das sessões: o login, o logout e a sessão de um token (o que o
//! extrator `AuthUser` chama a cada requisição).

use std::sync::Arc;

use daidalos_api::auth::{LoginRequest, LoginResponse, SessionUser};
use time::OffsetDateTime;

use super::domain::{Session, SessionTerm};
use super::error::{SessionsError, UnauthenticatedReason};
use super::repository::SessionRepository;
use crate::modules::users::{User, UserRepository};
use crate::ports::{
    Clock, IdGenerator, PasswordHash, PasswordHashError, PasswordHasher, SessionToken,
    SessionTokens,
};

/// As portas e repositórios que o [`SessionsService`] usa.
#[derive(Clone)]
pub struct SessionsPorts {
    /// Onde as sessões moram.
    pub sessions: Arc<dyn SessionRepository>,
    /// Onde as contas moram.
    pub users: Arc<dyn UserRepository>,
    /// Confere a senha do login.
    pub hasher: Arc<dyn PasswordHasher>,
    /// Sorteia o token e calcula o digest guardado.
    pub tokens: Arc<dyn SessionTokens>,
    /// Id da sessão nova.
    pub ids: Arc<dyn IdGenerator>,
    /// O "agora" do prazo e da renovação.
    pub clock: Arc<dyn Clock>,
}

/// Login, logout e a sessão de um token.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use daidalos_api::auth::LoginRequest;
/// use daidalos_server::infrastructure::{
///     Argon2PasswordHasher, RandomSessionTokens, SystemClock, UuidV7Generator,
/// };
/// use daidalos_server::modules::sessions::{PgSessionRepository, SessionsPorts, SessionsService};
/// use daidalos_server::modules::users::PgUserRepository;
///
/// # async fn login(pool: sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
/// let service = SessionsService::with_fresh_decoy(SessionsPorts {
///     sessions: Arc::new(PgSessionRepository::new(pool.clone())),
///     users: Arc::new(PgUserRepository::new(pool)),
///     hasher: Arc::new(Argon2PasswordHasher),
///     tokens: Arc::new(RandomSessionTokens),
///     ids: Arc::new(UuidV7Generator),
///     clock: Arc::new(SystemClock),
/// })?;
/// let response = service.login(&LoginRequest::new("mestre", "labirinto", true)?).await?;
/// assert_eq!(response.token.len(), 64);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct SessionsService {
    ports: SessionsPorts,
    decoy_hash: PasswordHash,
}

impl SessionsService {
    /// O serviço com o hash falso dado: é contra ele que a senha de um usuário
    /// inexistente é conferida, para os dois erros custarem o mesmo.
    #[must_use]
    pub fn new(ports: SessionsPorts, decoy_hash: PasswordHash) -> Self {
        Self { ports, decoy_hash }
    }

    /// O serviço com um hash falso novo, de um token sorteado que ninguém conhece.
    ///
    /// # Errors
    ///
    /// [`PasswordHashError::Hashing`] quando o hasher falha.
    pub fn with_fresh_decoy(ports: SessionsPorts) -> Result<Self, PasswordHashError> {
        let decoy_password = ports.tokens.issue();
        let decoy_hash = ports.hasher.hash(decoy_password.as_str())?;
        Ok(Self::new(ports, decoy_hash))
    }

    /// O "agora" do relógio do serviço (o limitador de tentativas usa o mesmo).
    #[must_use]
    pub fn now(&self) -> OffsetDateTime {
        self.ports.clock.now()
    }

    /// Confere usuário e senha, grava a sessão e só então devolve o token.
    ///
    /// # Errors
    ///
    /// [`SessionsError::InvalidCredentials`] para usuário inexistente ou senha
    /// errada; as variantes de banco e de hash quando a infraestrutura falha.
    pub async fn login(&self, request: &LoginRequest) -> Result<LoginResponse, SessionsError> {
        let found = self
            .ports
            .users
            .find_by_username(request.username())
            .await?;
        let Some(user) = self.verified_owner(found, request.password())? else {
            return Err(SessionsError::InvalidCredentials {
                username: request.username().to_owned(),
            });
        };
        let token = self.start_session(&user, request.remember()).await?;
        Ok(LoginResponse {
            token: token.as_str().to_owned(),
            user: session_user(&user),
        })
    }

    async fn start_session(
        &self,
        user: &User,
        remember: bool,
    ) -> Result<SessionToken, SessionsError> {
        let term = SessionTerm::from_remember(remember);
        let session = Session::started_at(self.ports.ids.new_id(), user.id, self.now(), term);
        let token = self.ports.tokens.issue();
        let digest = self.ports.tokens.digest(&token);
        self.ports.sessions.insert(&session, &digest).await?;
        Ok(token)
    }

    /// Apaga a sessão desse token; token sem sessão não é erro (logout idempotente).
    ///
    /// # Errors
    ///
    /// [`SessionsError::Sessions`] quando o banco falha.
    pub async fn logout(&self, token: &SessionToken) -> Result<(), SessionsError> {
        let digest = self.ports.tokens.digest(token);
        self.ports.sessions.delete_by_digest(&digest).await?;
        Ok(())
    }

    /// A sessão viva desse token com o dono dela, já renovada quando falta
    /// menos da metade do prazo. A vencida é apagada.
    ///
    /// # Errors
    ///
    /// [`SessionsError::Unauthenticated`] para token desconhecido ou sessão
    /// vencida; as variantes de banco quando o banco falha.
    pub async fn resolve(&self, token: &SessionToken) -> Result<(Session, User), SessionsError> {
        let digest = self.ports.tokens.digest(token);
        let Some((session, user)) = self.ports.sessions.find_by_digest(&digest).await? else {
            return Err(SessionsError::Unauthenticated(
                UnauthenticatedReason::UnknownSession,
            ));
        };
        let now = self.now();
        if session.is_expired_at(now) {
            self.ports.sessions.delete(session.id).await?;
            return Err(SessionsError::Unauthenticated(
                UnauthenticatedReason::ExpiredSession,
            ));
        }
        Ok((self.renewed(session, now).await?, user))
    }

    async fn renewed(
        &self,
        mut session: Session,
        now: OffsetDateTime,
    ) -> Result<Session, SessionsError> {
        let Some(expires_at) = session.renewal_at(now) else {
            return Ok(session);
        };
        self.ports.sessions.extend(session.id, expires_at).await?;
        session.expires_at = expires_at;
        Ok(session)
    }

    /// Sem conta, a senha é conferida contra o hash falso e o resultado descartado.
    fn verified_owner(
        &self,
        found: Option<User>,
        password: &str,
    ) -> Result<Option<User>, SessionsError> {
        let hash = found
            .as_ref()
            .map_or(&self.decoy_hash, |user| &user.password_hash);
        let matches = self.ports.hasher.verify(password, hash)?;
        Ok(found.filter(|_| matches))
    }
}

/// O usuário como a API devolve.
///
/// # Examples
///
/// ```
/// use daidalos_api::auth::UserRole;
/// use daidalos_server::modules::sessions::session_user;
/// use daidalos_server::modules::users::{User, Username};
/// use daidalos_server::ports::PasswordHash;
///
/// let user = User {
///     id: uuid::Uuid::from_u128(1),
///     username: Username::try_from("mestre")?,
///     password_hash: PasswordHash::new("$argon2id$..."),
///     role: UserRole::Admin,
/// };
/// assert_eq!(session_user(&user).id, "00000000-0000-0000-0000-000000000001");
/// # Ok::<(), daidalos_server::modules::users::UsersError>(())
/// ```
#[must_use]
pub fn session_user(user: &User) -> SessionUser {
    SessionUser {
        id: user.id.to_string(),
        username: user.username.as_str().to_owned(),
        role: user.role,
    }
}

#[cfg(test)]
mod tests {
    use daidalos_api::auth::UserRole;
    use time::Duration;
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;
    use crate::modules::users::Username;
    use crate::test_support::{
        FakeClock, InMemorySessionRepository, InMemoryUserRepository, RecordingPasswordHasher,
        SequentialIds, SequentialSessionTokens,
    };

    const START: OffsetDateTime = datetime!(2026-12-01 00:00 UTC);
    const DECOY: &str = "plain$decoy";

    struct Fixture {
        sessions: Arc<InMemorySessionRepository>,
        hasher: Arc<RecordingPasswordHasher>,
        clock: Arc<FakeClock>,
        service: SessionsService,
    }

    fn mestre() -> User {
        User {
            id: Uuid::from_u128(100),
            username: Username::try_from("mestre").unwrap(),
            password_hash: PasswordHash::new("plain$labirinto"),
            role: UserRole::Admin,
        }
    }

    fn ports_over(
        users: Arc<InMemoryUserRepository>,
        sessions: Arc<InMemorySessionRepository>,
        hasher: Arc<RecordingPasswordHasher>,
        clock: Arc<FakeClock>,
    ) -> SessionsPorts {
        SessionsPorts {
            sessions,
            users,
            hasher,
            tokens: Arc::new(SequentialSessionTokens::default()),
            ids: Arc::new(SequentialIds::default()),
            clock,
        }
    }

    async fn fixture() -> Fixture {
        let users = Arc::new(InMemoryUserRepository::default());
        users.insert(&mestre()).await.unwrap();
        let sessions = Arc::new(InMemorySessionRepository::new(Arc::clone(&users)));
        let hasher = Arc::new(RecordingPasswordHasher::default());
        let clock = Arc::new(FakeClock::new(START));
        let ports = ports_over(
            users,
            Arc::clone(&sessions),
            Arc::clone(&hasher),
            Arc::clone(&clock),
        );
        let service = SessionsService::new(ports, PasswordHash::new(DECOY));
        Fixture {
            sessions,
            hasher,
            clock,
            service,
        }
    }

    fn request(username: &str, password: &str, remember: bool) -> LoginRequest {
        LoginRequest::new(username, password, remember).unwrap()
    }

    fn token(number: u8) -> SessionToken {
        let mut bytes = [0u8; 32];
        bytes[31] = number;
        SessionToken::from_bytes(bytes)
    }

    impl Fixture {
        async fn login(&self, remember: bool) {
            let request = request("mestre", "labirinto", remember);
            self.service.login(&request).await.unwrap();
        }
    }

    #[tokio::test]
    async fn login_with_remember_stores_a_30_day_session_and_returns_its_token() {
        let fixture = fixture().await;

        let response = fixture
            .service
            .login(&request("Mestre", "labirinto", true))
            .await
            .unwrap();

        assert_eq!(response.token, token(1).as_str());
        assert_eq!(response.user, session_user(&mestre()));
        let expected = Session {
            id: Uuid::from_u128(1),
            user_id: mestre().id,
            expires_at: datetime!(2026-12-31 00:00 UTC),
            term: SessionTerm::Persistent,
        };
        assert_eq!(fixture.sessions.stored(), vec![expected]);
    }

    #[tokio::test]
    async fn login_without_remember_stores_a_12_hour_session() {
        let fixture = fixture().await;

        fixture.login(false).await;

        let stored = fixture.sessions.stored();
        assert_eq!(stored[0].expires_at, datetime!(2026-12-01 12:00 UTC));
        assert_eq!(stored[0].term, SessionTerm::Transient);
    }

    #[tokio::test]
    async fn unknown_user_is_checked_against_the_decoy_and_refused() {
        let fixture = fixture().await;

        let error = fixture
            .service
            .login(&request("icaro", "labirinto", true))
            .await
            .unwrap_err();

        assert!(
            matches!(&error, SessionsError::InvalidCredentials { username } if username == "icaro"),
            "{error:?}"
        );
        assert_eq!(fixture.hasher.verified_hashes(), vec![DECOY.to_owned()]);
        assert_eq!(fixture.sessions.stored(), Vec::<Session>::new());
    }

    #[tokio::test]
    async fn wrong_password_is_refused_like_an_unknown_user() {
        let fixture = fixture().await;

        let error = fixture
            .service
            .login(&request("mestre", "minotauro", true))
            .await
            .unwrap_err();

        assert!(
            matches!(&error, SessionsError::InvalidCredentials { username } if username == "mestre"),
            "{error:?}"
        );
        assert_eq!(
            fixture.hasher.verified_hashes(),
            vec!["plain$labirinto".to_owned()]
        );
        assert_eq!(fixture.sessions.stored(), Vec::<Session>::new());
    }

    #[tokio::test]
    async fn resolve_returns_the_owner_without_renewing_before_half() {
        let fixture = fixture().await;
        fixture.login(true).await;
        fixture.clock.advance(Duration::days(14));

        let (session, user) = fixture.service.resolve(&token(1)).await.unwrap();

        assert_eq!(user, mestre());
        assert_eq!(session.expires_at, datetime!(2026-12-31 00:00 UTC));
        assert_eq!(fixture.sessions.stored()[0].expires_at, session.expires_at);
    }

    #[tokio::test]
    async fn resolve_after_half_extends_the_session_from_now() {
        let fixture = fixture().await;
        fixture.login(true).await;
        fixture.clock.advance(Duration::days(16));

        let (session, _) = fixture.service.resolve(&token(1)).await.unwrap();

        let renewed = datetime!(2027-01-16 00:00 UTC);
        assert_eq!(session.expires_at, renewed);
        assert_eq!(fixture.sessions.stored()[0].expires_at, renewed);
    }

    #[tokio::test]
    async fn resolve_of_an_expired_session_deletes_it_and_refuses() {
        let fixture = fixture().await;
        fixture.login(false).await;
        fixture.clock.advance(Duration::hours(12));

        let error = fixture.service.resolve(&token(1)).await.unwrap_err();

        assert!(
            matches!(
                error,
                SessionsError::Unauthenticated(UnauthenticatedReason::ExpiredSession)
            ),
            "{error:?}"
        );
        assert_eq!(fixture.sessions.stored(), Vec::<Session>::new());
    }

    #[tokio::test]
    async fn resolve_of_an_unknown_token_refuses() {
        let fixture = fixture().await;

        let error = fixture.service.resolve(&token(9)).await.unwrap_err();

        assert!(
            matches!(
                error,
                SessionsError::Unauthenticated(UnauthenticatedReason::UnknownSession)
            ),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn logout_deletes_only_the_session_of_that_token() {
        let fixture = fixture().await;
        fixture.login(true).await;
        fixture.login(true).await;

        fixture.service.logout(&token(1)).await.unwrap();
        fixture.service.logout(&token(1)).await.unwrap();

        let stored = fixture.sessions.stored();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].id, Uuid::from_u128(2));
    }

    #[test]
    fn fresh_decoy_is_the_hash_of_an_issued_token() {
        let users = Arc::new(InMemoryUserRepository::default());
        let sessions = Arc::new(InMemorySessionRepository::new(Arc::clone(&users)));
        let hasher = Arc::new(RecordingPasswordHasher::default());
        let ports = ports_over(users, sessions, hasher, Arc::new(FakeClock::new(START)));

        let service = SessionsService::with_fresh_decoy(ports).unwrap();

        let expected = format!("plain${}", token(1).as_str());
        assert_eq!(service.decoy_hash.as_str(), expected);
    }
}
