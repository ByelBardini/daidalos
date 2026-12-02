//! O repositório de sessões contra o Postgres: grava, acha pelo digest com o dono,
//! estende, apaga, e o digest de um usuário nunca devolve a sessão de outro.

use std::error::Error;

use daidalos_api::auth::UserRole;
use daidalos_server::modules::sessions::{
    PgSessionRepository, Session, SessionRepository, SessionTerm,
};
use daidalos_server::modules::users::{PgUserRepository, User, UserRepository, Username};
use daidalos_server::ports::{PasswordHash, TokenDigest};
use sqlx::PgPool;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

const START: OffsetDateTime = datetime!(2026-12-01 00:00 UTC);

async fn saved_user(pool: &PgPool, id: u128, username: &str) -> Result<User, Box<dyn Error>> {
    let user = User {
        id: Uuid::from_u128(id),
        username: Username::try_from(username)?,
        password_hash: PasswordHash::new("$argon2id$v=19$m=19456,t=2,p=1$c2Fs$aGFzaA"),
        role: UserRole::Admin,
    };
    PgUserRepository::new(pool.clone()).insert(&user).await?;
    Ok(user)
}

fn session_of(id: u128, user: &User, term: SessionTerm) -> Session {
    Session::started_at(Uuid::from_u128(id), user.id, START, term)
}

#[sqlx::test(migrations = "./migrations")]
async fn inserted_session_is_found_by_digest_with_its_owner(pool: PgPool) {
    let owner = saved_user(&pool, 1, "mestre").await.unwrap();
    let sessions = PgSessionRepository::new(pool);
    let session = session_of(10, &owner, SessionTerm::Persistent);
    sessions
        .insert(&session, &TokenDigest([1; 32]))
        .await
        .unwrap();

    let found = sessions
        .find_by_digest(&TokenDigest([1; 32]))
        .await
        .unwrap();

    assert_eq!(found, Some((session, owner)));
}

#[sqlx::test(migrations = "./migrations")]
async fn transient_term_survives_the_round_trip(pool: PgPool) {
    let owner = saved_user(&pool, 1, "mestre").await.unwrap();
    let sessions = PgSessionRepository::new(pool);
    let session = session_of(10, &owner, SessionTerm::Transient);
    sessions
        .insert(&session, &TokenDigest([1; 32]))
        .await
        .unwrap();

    let (found, _) = sessions
        .find_by_digest(&TokenDigest([1; 32]))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(found.term, SessionTerm::Transient);
    assert_eq!(found.expires_at, datetime!(2026-12-01 12:00 UTC));
}

#[sqlx::test(migrations = "./migrations")]
async fn unknown_digest_is_none(pool: PgPool) {
    let owner = saved_user(&pool, 1, "mestre").await.unwrap();
    let sessions = PgSessionRepository::new(pool);
    let session = session_of(10, &owner, SessionTerm::Persistent);
    sessions
        .insert(&session, &TokenDigest([1; 32]))
        .await
        .unwrap();

    let found = sessions
        .find_by_digest(&TokenDigest([9; 32]))
        .await
        .unwrap();

    assert_eq!(found, None);
}

#[sqlx::test(migrations = "./migrations")]
async fn extend_moves_the_expiry(pool: PgPool) {
    let owner = saved_user(&pool, 1, "mestre").await.unwrap();
    let sessions = PgSessionRepository::new(pool);
    let session = session_of(10, &owner, SessionTerm::Persistent);
    sessions
        .insert(&session, &TokenDigest([1; 32]))
        .await
        .unwrap();
    let renewed = datetime!(2027-01-15 00:00:01 UTC);

    sessions.extend(session.id, renewed).await.unwrap();

    let (found, _) = sessions
        .find_by_digest(&TokenDigest([1; 32]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.expires_at, renewed);
}

#[sqlx::test(migrations = "./migrations")]
async fn delete_by_digest_is_true_once_then_false(pool: PgPool) {
    let owner = saved_user(&pool, 1, "mestre").await.unwrap();
    let sessions = PgSessionRepository::new(pool);
    let session = session_of(10, &owner, SessionTerm::Persistent);
    sessions
        .insert(&session, &TokenDigest([1; 32]))
        .await
        .unwrap();

    assert!(
        sessions
            .delete_by_digest(&TokenDigest([1; 32]))
            .await
            .unwrap()
    );
    assert!(
        !sessions
            .delete_by_digest(&TokenDigest([1; 32]))
            .await
            .unwrap()
    );
    assert_eq!(
        sessions
            .find_by_digest(&TokenDigest([1; 32]))
            .await
            .unwrap(),
        None
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn delete_by_id_removes_only_that_session(pool: PgPool) {
    let owner = saved_user(&pool, 1, "mestre").await.unwrap();
    let sessions = PgSessionRepository::new(pool);
    let first = session_of(10, &owner, SessionTerm::Persistent);
    let second = session_of(11, &owner, SessionTerm::Transient);
    sessions
        .insert(&first, &TokenDigest([1; 32]))
        .await
        .unwrap();
    sessions
        .insert(&second, &TokenDigest([2; 32]))
        .await
        .unwrap();

    sessions.delete(first.id).await.unwrap();

    assert_eq!(
        sessions
            .find_by_digest(&TokenDigest([1; 32]))
            .await
            .unwrap(),
        None
    );
    assert!(
        sessions
            .find_by_digest(&TokenDigest([2; 32]))
            .await
            .unwrap()
            .is_some()
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn digest_of_one_user_never_returns_another_users_session(pool: PgPool) {
    let alice = saved_user(&pool, 1, "alice").await.unwrap();
    let bruno = saved_user(&pool, 2, "bruno").await.unwrap();
    let sessions = PgSessionRepository::new(pool);
    let of_alice = session_of(10, &alice, SessionTerm::Persistent);
    let of_bruno = session_of(11, &bruno, SessionTerm::Persistent);
    sessions
        .insert(&of_alice, &TokenDigest([1; 32]))
        .await
        .unwrap();
    sessions
        .insert(&of_bruno, &TokenDigest([2; 32]))
        .await
        .unwrap();

    let found = sessions
        .find_by_digest(&TokenDigest([2; 32]))
        .await
        .unwrap();

    assert_eq!(found, Some((of_bruno, bruno)));
}

#[sqlx::test(migrations = "./migrations")]
async fn persistent_column_defaults_to_false(pool: PgPool) {
    let owner = saved_user(&pool, 1, "mestre").await.unwrap();
    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(Uuid::from_u128(10))
    .bind(owner.id)
    .bind([1_u8; 32].as_slice())
    .bind(START)
    .execute(&pool)
    .await
    .unwrap();

    let (found, _) = PgSessionRepository::new(pool)
        .find_by_digest(&TokenDigest([1; 32]))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(found.term, SessionTerm::Transient);
}
