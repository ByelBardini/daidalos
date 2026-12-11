//! Depois das migrações o banco só tem as tabelas de conta (`users` e `sessions`):
//! as restrições que ele garante sozinho e o fim das rotas da biblioteca.

mod support;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use daidalos_server::app::AppPorts;
use sqlx::PgPool;
use sqlx::error::{DatabaseError, ErrorKind};
use support::{json_request, send, signed_in};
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

fn assert_violation<T: std::fmt::Debug>(
    result: Result<T, sqlx::Error>,
    kind: ErrorKind,
    constraint: &str,
) {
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

async fn public_tables(pool: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables \
         WHERE table_schema = 'public' AND table_name <> '_sqlx_migrations' \
         ORDER BY table_name",
    )
    .fetch_all(pool)
    .await
}

// Fase 5 do plano 2026-12-10-app-local-instalador: a biblioteca saiu do server.
#[sqlx::test(migrations = "./migrations")]
async fn after_the_migrations_only_the_account_tables_exist(pool: PgPool) {
    let tables = public_tables(&pool).await.unwrap();
    assert_eq!(tables, ["sessions", "users"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn get_maps_with_a_valid_session_answers_404(pool: PgPool) {
    let signed = signed_in(&pool, Arc::clone(&AppPorts::production().clock))
        .await
        .unwrap();
    let me = json_request(Method::GET, "/me", Some(&signed.token), None).unwrap();
    assert_eq!(
        send(&signed.router, me).await.unwrap().status,
        StatusCode::OK
    );
    let maps = json_request(Method::GET, "/maps", Some(&signed.token), None).unwrap();
    assert_eq!(
        send(&signed.router, maps).await.unwrap().status,
        StatusCode::NOT_FOUND
    );
}
