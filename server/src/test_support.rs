//! Fakes nomeados das portas, para os testes de domínio e serviço sem I/O.

use std::collections::VecDeque;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::cli::PasswordPrompt;
use crate::infrastructure::RandomSessionTokens;
use crate::modules::sessions::{Session, SessionRepository, SessionRepositoryFuture};
use crate::modules::users::{User, UserRepository, UserRepositoryError, UserRepositoryFuture};
use crate::ports::{
    Clock, IdGenerator, PasswordHash, PasswordHashError, PasswordHasher, SessionToken,
    SessionTokens, TokenDigest,
};

const PLAIN_HASH_PREFIX: &str = "plain$";

/// Relógio parado numa hora fixa, que só anda com [`FakeClock::advance`].
pub(crate) struct FakeClock {
    now: Mutex<OffsetDateTime>,
}

impl FakeClock {
    pub(crate) fn new(at: OffsetDateTime) -> Self {
        Self {
            now: Mutex::new(at),
        }
    }

    pub(crate) fn advance(&self, by: Duration) {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        *now += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> OffsetDateTime {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Hash `"plain$" + senha`: confere senha sem o custo do argon2.
pub(crate) struct PlainPasswordHasher;

impl PasswordHasher for PlainPasswordHasher {
    fn hash(&self, password: &str) -> Result<PasswordHash, PasswordHashError> {
        Ok(PasswordHash::new(format!("{PLAIN_HASH_PREFIX}{password}")))
    }

    fn verify(&self, password: &str, hash: &PasswordHash) -> Result<bool, PasswordHashError> {
        let Some(stored) = hash.as_str().strip_prefix(PLAIN_HASH_PREFIX) else {
            return Err(PasswordHashError::malformed(hash));
        };
        Ok(stored == password)
    }
}

/// Tokens `"000…01"`, `"000…02"`…; o digest é o SHA-256 real.
#[derive(Default)]
pub(crate) struct SequentialSessionTokens {
    issued: AtomicU64,
}

impl SessionTokens for SequentialSessionTokens {
    fn issue(&self) -> SessionToken {
        let number = self.issued.fetch_add(1, Ordering::SeqCst) + 1;
        let mut bytes = [0u8; 32];
        bytes[24..].copy_from_slice(&number.to_be_bytes());
        SessionToken::from_bytes(bytes)
    }

    fn digest(&self, token: &SessionToken) -> TokenDigest {
        RandomSessionTokens.digest(token)
    }
}

/// Ids `00000000-…-000000000001`, `…02`…, sempre crescentes.
#[derive(Default)]
pub(crate) struct SequentialIds {
    issued: AtomicU64,
}

impl IdGenerator for SequentialIds {
    fn new_id(&self) -> Uuid {
        let number = self.issued.fetch_add(1, Ordering::SeqCst) + 1;
        Uuid::from_u128(u128::from(number))
    }
}

/// Contas num `Vec`, com a mesma regra do índice `users_username_lower_key`.
#[derive(Default)]
pub(crate) struct InMemoryUserRepository {
    users: Mutex<Vec<User>>,
}

impl InMemoryUserRepository {
    fn insert_now(&self, user: &User) -> Result<(), UserRepositoryError> {
        let mut users = self.users.lock().unwrap_or_else(PoisonError::into_inner);
        if users.iter().any(|stored| stored.username == user.username) {
            return Err(UserRepositoryError::UsernameTaken {
                username: user.username.as_str().to_owned(),
            });
        }
        users.push(user.clone());
        Ok(())
    }

    fn find_now(&self, username: &str) -> Option<User> {
        let users = self.users.lock().unwrap_or_else(PoisonError::into_inner);
        let lowered = username.to_lowercase();
        users
            .iter()
            .find(|stored| stored.username.as_str() == lowered)
            .cloned()
    }

    pub(crate) fn find_by_id_now(&self, id: Uuid) -> Option<User> {
        let users = self.users.lock().unwrap_or_else(PoisonError::into_inner);
        users.iter().find(|stored| stored.id == id).cloned()
    }
}

impl UserRepository for InMemoryUserRepository {
    fn insert<'a>(&'a self, user: &'a User) -> UserRepositoryFuture<'a, ()> {
        let inserted = self.insert_now(user);
        Box::pin(async move { inserted })
    }

    fn find_by_username<'a>(&'a self, username: &'a str) -> UserRepositoryFuture<'a, Option<User>> {
        let found = self.find_now(username);
        Box::pin(async move { Ok(found) })
    }
}

/// Sessões num `Vec` com o digest de cada uma; o dono vem do repositório de contas dado.
pub(crate) struct InMemorySessionRepository {
    users: Arc<InMemoryUserRepository>,
    rows: Mutex<Vec<(Session, TokenDigest)>>,
}

impl InMemorySessionRepository {
    pub(crate) fn new(users: Arc<InMemoryUserRepository>) -> Self {
        Self {
            users,
            rows: Mutex::new(Vec::new()),
        }
    }

    /// As sessões gravadas, na ordem do `insert`.
    pub(crate) fn stored(&self) -> Vec<Session> {
        let rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        rows.iter().map(|(session, _)| session.clone()).collect()
    }

    fn find_now(&self, digest: &TokenDigest) -> Option<(Session, User)> {
        let rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let (session, _) = rows.iter().find(|(_, stored)| stored == digest)?;
        let owner = self.users.find_by_id_now(session.user_id)?;
        Some((session.clone(), owner))
    }

    fn update_now(&self, id: Uuid, expires_at: OffsetDateTime) {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        for (session, _) in rows.iter_mut().filter(|(session, _)| session.id == id) {
            session.expires_at = expires_at;
        }
    }

    fn remove_where(&self, keep: impl Fn(&(Session, TokenDigest)) -> bool) -> bool {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let before = rows.len();
        rows.retain(keep);
        rows.len() < before
    }
}

impl SessionRepository for InMemorySessionRepository {
    fn insert<'a>(
        &'a self,
        session: &'a Session,
        digest: &'a TokenDigest,
    ) -> SessionRepositoryFuture<'a, ()> {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        rows.push((session.clone(), *digest));
        Box::pin(async { Ok(()) })
    }

    fn find_by_digest<'a>(
        &'a self,
        digest: &'a TokenDigest,
    ) -> SessionRepositoryFuture<'a, Option<(Session, User)>> {
        let found = self.find_now(digest);
        Box::pin(async move { Ok(found) })
    }

    fn extend(&self, id: Uuid, expires_at: OffsetDateTime) -> SessionRepositoryFuture<'_, ()> {
        self.update_now(id, expires_at);
        Box::pin(async { Ok(()) })
    }

    fn delete_by_digest<'a>(
        &'a self,
        digest: &'a TokenDigest,
    ) -> SessionRepositoryFuture<'a, bool> {
        let removed = self.remove_where(|(_, stored)| stored != digest);
        Box::pin(async move { Ok(removed) })
    }

    fn delete(&self, id: Uuid) -> SessionRepositoryFuture<'_, ()> {
        self.remove_where(|(session, _)| session.id != id);
        Box::pin(async { Ok(()) })
    }
}

/// [`PlainPasswordHasher`] que anota cada hash conferido no `verify`.
#[derive(Default)]
pub(crate) struct RecordingPasswordHasher {
    verified: Mutex<Vec<String>>,
}

impl RecordingPasswordHasher {
    /// Os hashes passados ao `verify`, em ordem.
    pub(crate) fn verified_hashes(&self) -> Vec<String> {
        self.verified
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PasswordHasher for RecordingPasswordHasher {
    fn hash(&self, password: &str) -> Result<PasswordHash, PasswordHashError> {
        PlainPasswordHasher.hash(password)
    }

    fn verify(&self, password: &str, hash: &PasswordHash) -> Result<bool, PasswordHashError> {
        let mut verified = self.verified.lock().unwrap_or_else(PoisonError::into_inner);
        verified.push(hash.as_str().to_owned());
        PlainPasswordHasher.verify(password, hash)
    }
}

/// Responde as perguntas de senha com as respostas dadas, em ordem; sem
/// resposta sobrando, é `UnexpectedEof`.
pub(crate) struct ScriptedPasswordPrompt {
    answers: Mutex<VecDeque<String>>,
}

impl ScriptedPasswordPrompt {
    pub(crate) fn new(answers: &[&str]) -> Self {
        let answers = answers.iter().map(|&answer| answer.to_owned()).collect();
        Self {
            answers: Mutex::new(answers),
        }
    }
}

impl PasswordPrompt for ScriptedPasswordPrompt {
    fn ask(&self, label: &str) -> io::Result<String> {
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.pop_front().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::UnexpectedEof,
                format!("no scripted answer for {label:?}"),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_clock_advance_adds_the_duration() {
        let clock = FakeClock::new(OffsetDateTime::UNIX_EPOCH);

        clock.advance(Duration::days(31));

        assert_eq!(clock.now(), OffsetDateTime::UNIX_EPOCH + Duration::days(31));
    }

    #[test]
    fn plain_hasher_verifies_only_the_same_password() {
        let hash = PlainPasswordHasher.hash("dedalo").unwrap();

        assert_eq!(hash.as_str(), "plain$dedalo");
        assert!(PlainPasswordHasher.verify("dedalo", &hash).unwrap());
        assert!(!PlainPasswordHasher.verify("icaro", &hash).unwrap());
    }

    #[test]
    fn plain_hasher_rejects_foreign_hash_as_malformed() {
        let result = PlainPasswordHasher.verify("dedalo", &PasswordHash::new("lixo"));

        assert!(matches!(result, Err(PasswordHashError::Malformed { .. })));
    }

    #[test]
    fn sequential_tokens_count_from_one() {
        let tokens = SequentialSessionTokens::default();

        let first = tokens.issue();
        let second = tokens.issue();

        assert_eq!(first.as_str(), format!("{}01", "0".repeat(62)));
        assert_eq!(second.as_str(), format!("{}02", "0".repeat(62)));
        assert_ne!(tokens.digest(&first), tokens.digest(&second));
    }

    #[test]
    fn sequential_ids_count_from_one() {
        let ids = SequentialIds::default();

        assert_eq!(ids.new_id(), Uuid::from_u128(1));
        assert_eq!(ids.new_id(), Uuid::from_u128(2));
    }

    #[test]
    fn scripted_prompt_answers_in_order_then_runs_out() {
        let prompt = ScriptedPasswordPrompt::new(&["um", "dois"]);

        assert_eq!(prompt.ask("a").unwrap(), "um");
        assert_eq!(prompt.ask("b").unwrap(), "dois");
        assert_eq!(
            prompt.ask("c").unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }
}
