//! As migrações de `users`, `sessions` e da biblioteca (`folders`, `maps`, `tags`,
//! `map_tags`): as restrições que o banco garante sozinho.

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

struct FolderRow<'a> {
    id: Uuid,
    owner_id: Uuid,
    parent_id: Option<Uuid>,
    name: &'a str,
}

async fn insert_folder_row(pool: &PgPool, row: FolderRow<'_>) -> Result<Uuid, sqlx::Error> {
    sqlx::query("INSERT INTO folders (id, owner_id, parent_id, name) VALUES ($1, $2, $3, $4)")
        .bind(row.id)
        .bind(row.owner_id)
        .bind(row.parent_id)
        .bind(row.name)
        .execute(pool)
        .await?;
    Ok(row.id)
}

async fn insert_folder(
    pool: &PgPool,
    owner_id: Uuid,
    parent_id: Option<Uuid>,
    name: &str,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    insert_folder_row(
        pool,
        FolderRow {
            id,
            owner_id,
            parent_id,
            name,
        },
    )
    .await
}

async fn insert_map(
    pool: &PgPool,
    owner_id: Uuid,
    folder_id: Option<Uuid>,
    name: &str,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO maps (id, owner_id, folder_id, name, document, schema_version) \
         VALUES ($1, $2, $3, $4, '{}'::jsonb, 1)",
    )
    .bind(id)
    .bind(owner_id)
    .bind(folder_id)
    .bind(name)
    .execute(pool)
    .await?;
    Ok(id)
}

async fn insert_tag(pool: &PgPool, owner_id: Uuid, name: &str) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO tags (id, owner_id, name) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(owner_id)
        .bind(name)
        .execute(pool)
        .await?;
    Ok(id)
}

async fn tag_map(pool: &PgPool, map_id: Uuid, tag_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO map_tags (map_id, tag_id) VALUES ($1, $2)")
        .bind(map_id)
        .bind(tag_id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn trash_map_with_folder(
    pool: &PgPool,
    map_id: Uuid,
    folder_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE maps SET deleted_at = now(), trash_root_id = $2 WHERE id = $1")
        .bind(map_id)
        .bind(folder_id)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Clone, Copy)]
enum LibraryTable {
    Users,
    Folders,
    Maps,
}

impl LibraryTable {
    fn delete_statement(self) -> &'static str {
        match self {
            Self::Users => "DELETE FROM users WHERE id = $1",
            Self::Folders => "DELETE FROM folders WHERE id = $1",
            Self::Maps => "DELETE FROM maps WHERE id = $1",
        }
    }
}

async fn delete_row(pool: &PgPool, table: LibraryTable, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(table.delete_statement())
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn count_library_rows(
    pool: &PgPool,
    owner_id: Uuid,
    map_id: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM folders WHERE owner_id = $1) \
              + (SELECT count(*) FROM maps WHERE owner_id = $1) \
              + (SELECT count(*) FROM tags WHERE owner_id = $1) \
              + (SELECT count(*) FROM map_tags WHERE map_id = $2)",
    )
    .bind(owner_id)
    .bind(map_id)
    .fetch_one(pool)
    .await
}

#[sqlx::test(migrations = "./migrations")]
async fn the_library_tables_exist(pool: PgPool) {
    let found: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables \
         WHERE table_schema = 'public' AND table_name = ANY($1)",
    )
    .bind(["folders", "maps", "tags", "map_tags"])
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(found, 4);
}

#[sqlx::test(migrations = "./migrations")]
async fn tag_names_differing_only_by_case_collide_for_one_owner(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    insert_tag(&pool, owner, "Masmorra").await.unwrap();
    let result = insert_tag(&pool, owner, "masmorra").await;
    assert_violation(
        result,
        ErrorKind::UniqueViolation,
        "tags_owner_name_lower_key",
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn the_same_tag_name_is_free_for_another_owner(pool: PgPool) {
    let mestre = insert_user(&pool, "mestre", "admin").await.unwrap();
    let jogadora = insert_user(&pool, "jogadora", "user").await.unwrap();
    insert_tag(&pool, mestre, "Masmorra").await.unwrap();
    insert_tag(&pool, jogadora, "masmorra").await.unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn map_names_refuse_empty_and_longer_than_120(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    insert_map(&pool, owner, None, &"m".repeat(120))
        .await
        .unwrap();
    let empty = insert_map(&pool, owner, None, "").await;
    assert_violation(empty, ErrorKind::CheckViolation, "maps_name_check");
    let long = insert_map(&pool, owner, None, &"m".repeat(121)).await;
    assert_violation(long, ErrorKind::CheckViolation, "maps_name_check");
}

#[sqlx::test(migrations = "./migrations")]
async fn folder_names_refuse_longer_than_80(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    insert_folder(&pool, owner, None, &"p".repeat(80))
        .await
        .unwrap();
    let long = insert_folder(&pool, owner, None, &"p".repeat(81)).await;
    assert_violation(long, ErrorKind::CheckViolation, "folders_name_check");
}

#[sqlx::test(migrations = "./migrations")]
async fn tag_names_refuse_longer_than_40(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    insert_tag(&pool, owner, &"t".repeat(40)).await.unwrap();
    let long = insert_tag(&pool, owner, &"t".repeat(41)).await;
    assert_violation(long, ErrorKind::CheckViolation, "tags_name_check");
}

#[sqlx::test(migrations = "./migrations")]
async fn trash_root_without_deleted_at_is_refused(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    let folder = insert_folder(&pool, owner, None, "Ravenloft")
        .await
        .unwrap();
    let map = insert_map(&pool, owner, Some(folder), "Ponte")
        .await
        .unwrap();
    let result = sqlx::query("UPDATE maps SET trash_root_id = $2 WHERE id = $1")
        .bind(map)
        .bind(folder)
        .execute(&pool)
        .await;
    assert_violation(
        result,
        ErrorKind::CheckViolation,
        "maps_trash_root_requires_deleted_at",
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn folder_trash_root_without_deleted_at_is_refused(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    let root = insert_folder(&pool, owner, None, "Ravenloft")
        .await
        .unwrap();
    let child = insert_folder(&pool, owner, Some(root), "Castelo")
        .await
        .unwrap();
    let result = sqlx::query("UPDATE folders SET trash_root_id = $2 WHERE id = $1")
        .bind(child)
        .bind(root)
        .execute(&pool)
        .await;
    assert_violation(
        result,
        ErrorKind::CheckViolation,
        "folders_trash_root_requires_deleted_at",
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_a_folder_with_a_map_is_refused(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    let folder = insert_folder(&pool, owner, None, "Ravenloft")
        .await
        .unwrap();
    insert_map(&pool, owner, Some(folder), "Ponte")
        .await
        .unwrap();
    let result = delete_row(&pool, LibraryTable::Folders, folder).await;
    assert_violation(
        result,
        ErrorKind::ForeignKeyViolation,
        "maps_folder_id_fkey",
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_a_folder_with_a_subfolder_is_refused(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    let root = insert_folder(&pool, owner, None, "Ravenloft")
        .await
        .unwrap();
    insert_folder(&pool, owner, Some(root), "Castelo")
        .await
        .unwrap();
    let result = delete_row(&pool, LibraryTable::Folders, root).await;
    assert_violation(
        result,
        ErrorKind::ForeignKeyViolation,
        "folders_parent_id_fkey",
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_the_trash_root_of_a_map_is_refused(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    let folder = insert_folder(&pool, owner, None, "Ravenloft")
        .await
        .unwrap();
    let map = insert_map(&pool, owner, None, "Ponte").await.unwrap();
    trash_map_with_folder(&pool, map, folder).await.unwrap();
    let result = delete_row(&pool, LibraryTable::Folders, folder).await;
    assert_violation(
        result,
        ErrorKind::ForeignKeyViolation,
        "maps_trash_root_id_fkey",
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn a_folder_cannot_be_its_own_parent(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    let id = Uuid::now_v7();
    let row = FolderRow {
        id,
        owner_id: owner,
        parent_id: Some(id),
        name: "Ravenloft",
    };
    let result = insert_folder_row(&pool, row).await;
    assert_violation(result, ErrorKind::CheckViolation, "folders_parent_not_self");
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_a_map_unlinks_its_tags(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    let map = insert_map(&pool, owner, None, "Ponte").await.unwrap();
    let tag = insert_tag(&pool, owner, "masmorra").await.unwrap();
    tag_map(&pool, map, tag).await.unwrap();
    delete_row(&pool, LibraryTable::Maps, map).await.unwrap();
    let links: i64 = sqlx::query_scalar("SELECT count(*) FROM map_tags WHERE tag_id = $1")
        .bind(tag)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(links, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_a_user_deletes_their_library(pool: PgPool) {
    let owner = insert_user(&pool, "mestre", "admin").await.unwrap();
    let root = insert_folder(&pool, owner, None, "Ravenloft")
        .await
        .unwrap();
    let child = insert_folder(&pool, owner, Some(root), "Castelo")
        .await
        .unwrap();
    let map = insert_map(&pool, owner, Some(child), "Ponte")
        .await
        .unwrap();
    let trashed = insert_map(&pool, owner, None, "Torre").await.unwrap();
    trash_map_with_folder(&pool, trashed, root).await.unwrap();
    let tag = insert_tag(&pool, owner, "masmorra").await.unwrap();
    tag_map(&pool, map, tag).await.unwrap();
    assert_eq!(count_library_rows(&pool, owner, map).await.unwrap(), 6);
    delete_row(&pool, LibraryTable::Users, owner).await.unwrap();
    assert_eq!(count_library_rows(&pool, owner, map).await.unwrap(), 0);
}
