//! A migração de `users` e `sessions`: as restrições que o banco garante sozinho.

use sqlx::PgPool;
use sqlx::error::{DatabaseError, ErrorKind};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

async fn insert_user(pool: &PgPool, username: &str, role: &str) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, role) VALUES ($1, $2, 'hash', $3)",
    )
    .bind(id)
    .bind(username)
    .bind(role)
    .execute(pool)
    .await?;
    Ok(id)
}

async fn insert_session(
    pool: &PgPool,
    user_id: Uuid,
    token_hash: &[u8],
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(user_id)
    .bind(token_hash)
    .bind(OffsetDateTime::now_utc() + Duration::days(30))
    .execute(pool)
    .await?;
    Ok(id)
}

async fn count_sessions_of(pool: &PgPool, user_id: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await
}

fn assert_violation(result: Result<Uuid, sqlx::Error>, kind: ErrorKind, constraint: &str) {
    let error = result.err();
    let database_error = error.as_ref().and_then(sqlx::Error::as_database_error);
    assert_eq!(
        database_error.map(DatabaseError::kind),
        Some(kind),
        "{error:?}"
    );
    assert_eq!(
        database_error.and_then(DatabaseError::constraint),
        Some(constraint),
        "{error:?}"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn users_accept_the_admin_and_user_roles(pool: PgPool) {
    insert_user(&pool, "mestre", "admin").await.unwrap();
    insert_user(&pool, "jogadora", "user").await.unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn users_refuse_a_role_outside_the_check(pool: PgPool) {
    let result = insert_user(&pool, "mestre", "owner").await;
    assert_violation(result, ErrorKind::CheckViolation, "users_role_check");
}

#[sqlx::test(migrations = "./migrations")]
async fn usernames_differing_only_by_case_collide(pool: PgPool) {
    insert_user(&pool, "Mestre", "admin").await.unwrap();
    let result = insert_user(&pool, "mestre", "user").await;
    assert_violation(
        result,
        ErrorKind::UniqueViolation,
        "users_username_lower_key",
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn sessions_refuse_an_unknown_user(pool: PgPool) {
    let result = insert_session(&pool, Uuid::now_v7(), b"token-hash").await;
    assert_violation(
        result,
        ErrorKind::ForeignKeyViolation,
        "sessions_user_id_fkey",
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_a_user_deletes_their_sessions(pool: PgPool) {
    let user_id = insert_user(&pool, "mestre", "admin").await.unwrap();
    insert_session(&pool, user_id, b"token-a").await.unwrap();
    insert_session(&pool, user_id, b"token-b").await.unwrap();
    assert_eq!(count_sessions_of(&pool, user_id).await.unwrap(), 2);
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(count_sessions_of(&pool, user_id).await.unwrap(), 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn two_sessions_cannot_share_a_token_hash(pool: PgPool) {
    let user_id = insert_user(&pool, "mestre", "admin").await.unwrap();
    insert_session(&pool, user_id, b"same-hash").await.unwrap();
    let result = insert_session(&pool, user_id, b"same-hash").await;
    assert_violation(
        result,
        ErrorKind::UniqueViolation,
        "sessions_token_hash_key",
    );
}
