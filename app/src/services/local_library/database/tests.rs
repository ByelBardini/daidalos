use std::path::Path;

use sqlx::migrate::Migrator;

use super::*;
use crate::services::local_library::fixtures::{ScratchDir, library_over, new_map};

const EXTRA_MIGRATION: &str = "29990101000000_add_extra.sql";

/// As migrações do app mais uma do futuro, como uma versão nova teria.
async fn newer_app(directory: &Path) -> Migrator {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    std::fs::create_dir_all(directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    std::fs::write(
        directory.join(EXTRA_MIGRATION),
        "CREATE TABLE extra (id INTEGER);",
    )
    .unwrap();
    Migrator::new(directory).await.unwrap()
}

async fn has_table(path: &Path, table: &str) -> bool {
    let options = SqliteConnectOptions::new().filename(path);
    let mut connection = options.connect().await.unwrap();
    let found: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = ?)")
            .bind(table)
            .fetch_one(&mut connection)
            .await
            .unwrap();
    connection.close().await.unwrap();
    found
}

async fn map_names(database: LocalDatabase) -> Vec<String> {
    let names = sqlx::query_scalar("SELECT name FROM maps ORDER BY name")
        .fetch_all(database.pool())
        .await
        .unwrap();
    database.close().await;
    names
}

async fn create_with_one_map(path: &Path) {
    let library = library_over(LocalDatabase::open(path).await.unwrap());
    library
        .maps
        .create(&new_map("Taverna", None))
        .await
        .unwrap();
    library.database.close().await;
}

#[tokio::test]
async fn a_missing_database_is_created_with_the_schema_in_wal_mode() {
    let scratch = ScratchDir::new("create");
    let path = library_path(scratch.path());

    let database = LocalDatabase::open(&path).await.unwrap();

    let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(database.pool())
        .await
        .unwrap();
    database.close().await;
    assert_eq!(mode, "wal");
    for table in ["folders", "maps", "tags", "map_tags"] {
        assert!(has_table(&path, table).await, "{table}");
    }
}

#[tokio::test]
async fn reopening_keeps_what_was_saved_without_a_backup() {
    let scratch = ScratchDir::new("reopen");
    let path = library_path(scratch.path());
    create_with_one_map(&path).await;

    let reopened = LocalDatabase::open(&path).await.unwrap();

    assert_eq!(map_names(reopened).await, ["Taverna"]);
    assert!(!path.with_file_name("library.db.bak").exists());
}

#[tokio::test]
async fn a_pending_migration_copies_the_database_before_applying() {
    let scratch = ScratchDir::new("backup");
    let path = library_path(scratch.path());
    create_with_one_map(&path).await;
    let newer = newer_app(&scratch.path().join("newer")).await;

    let migrated = LocalDatabase::open_with(&path, &newer).await.unwrap();
    migrated.close().await;

    let backup = path.with_file_name("library.db.bak");
    assert!(has_table(&path, "extra").await);
    assert!(!has_table(&backup, "extra").await);
    let copy = LocalDatabase::open(&backup).await.unwrap();
    assert_eq!(map_names(copy).await, ["Taverna"]);
}

#[tokio::test]
async fn a_database_of_a_newer_app_is_refused_citing_the_path_and_left_intact() {
    let scratch = ScratchDir::new("newer");
    let path = library_path(scratch.path());
    let newer = newer_app(&scratch.path().join("newer")).await;
    LocalDatabase::open_with(&path, &newer)
        .await
        .unwrap()
        .close()
        .await;
    let before = std::fs::read(&path).unwrap();

    let error = LocalDatabase::open(&path).await.unwrap_err();

    assert!(
        matches!(
            error,
            LocalDatabaseError::NewerThanApp {
                found: 29_990_101_000_000,
                latest: 20_261_210_000_000,
                ..
            }
        ),
        "{error}"
    );
    assert!(
        error.to_string().contains(path.to_str().unwrap()),
        "{error}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert!(!path.with_file_name("library.db.bak").exists());
}

#[tokio::test]
async fn a_file_that_is_not_a_database_is_refused_citing_the_path() {
    let scratch = ScratchDir::new("garbage");
    let path = scratch.path().join("library.db");
    std::fs::write(
        &path,
        "isto não é um banco, é só um texto qualquer".repeat(40),
    )
    .unwrap();

    let error = LocalDatabase::open(&path).await.unwrap_err();

    assert!(matches!(error, LocalDatabaseError::Open { .. }), "{error}");
    assert!(
        error.to_string().contains(path.to_str().unwrap()),
        "{error}"
    );
}

#[tokio::test]
async fn a_folder_that_cannot_be_created_is_refused_citing_the_path() {
    let scratch = ScratchDir::new("blocked");
    std::fs::write(
        scratch.path().join(".daidalos"),
        "um arquivo no lugar da pasta",
    )
    .unwrap();

    let error = LocalDatabase::open(&library_path(scratch.path()))
        .await
        .unwrap_err();

    assert!(
        matches!(error, LocalDatabaseError::Directory { .. }),
        "{error}"
    );
}
