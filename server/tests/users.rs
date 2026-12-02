//! O repositório de contas contra o Postgres: grava, acha em qualquer caixa e
//! recusa o nome repetido pelo índice `users_username_lower_key`.

use daidalos_api::auth::UserRole;
use daidalos_server::modules::users::{
    PgUserRepository, User, UserRepository, UserRepositoryError, Username, UsersError,
};
use daidalos_server::ports::PasswordHash;
use sqlx::PgPool;
use uuid::Uuid;

fn user_named(id: u128, username: &str) -> Result<User, UsersError> {
    Ok(User {
        id: Uuid::from_u128(id),
        username: Username::try_from(username)?,
        password_hash: PasswordHash::new("$argon2id$v=19$m=19456,t=2,p=1$c2Fs$aGFzaA"),
        role: UserRole::Admin,
    })
}

#[sqlx::test(migrations = "./migrations")]
async fn inserted_user_is_found_by_name_in_any_case(pool: PgPool) {
    let users = PgUserRepository::new(pool);
    let user = user_named(1, "mestre").unwrap();

    users.insert(&user).await.unwrap();

    assert_eq!(users.find_by_username("MESTRE").await.unwrap(), Some(user));
}

#[sqlx::test(migrations = "./migrations")]
async fn second_insert_of_the_same_name_in_another_case_is_taken(pool: PgPool) {
    let users = PgUserRepository::new(pool);
    users
        .insert(&user_named(1, "mestre").unwrap())
        .await
        .unwrap();
    let mut repeated = user_named(2, "mestre").unwrap();
    repeated.username = Username::try_from("Mestre").unwrap();

    let error = users.insert(&repeated).await.unwrap_err();

    assert!(
        matches!(&error, UserRepositoryError::UsernameTaken { username } if username == "mestre"),
        "{error:?}"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn unknown_name_is_none(pool: PgPool) {
    let users = PgUserRepository::new(pool);
    users
        .insert(&user_named(1, "mestre").unwrap())
        .await
        .unwrap();

    assert_eq!(users.find_by_username("ninguem").await.unwrap(), None);
}

#[sqlx::test(migrations = "./migrations")]
async fn row_with_an_unknown_role_is_corrupt(pool: PgPool) {
    sqlx::query("ALTER TABLE users DROP CONSTRAINT users_role_check")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, role) VALUES ($1, 'mestre', 'h', 'owner')",
    )
    .bind(Uuid::from_u128(1))
    .execute(&pool)
    .await
    .unwrap();

    let error = PgUserRepository::new(pool)
        .find_by_username("mestre")
        .await
        .unwrap_err();

    assert!(error.to_string().contains("\"owner\""), "{error}");
}
