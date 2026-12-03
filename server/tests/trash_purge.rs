//! O expurgo da lixeira contra o Postgres: o que passou de 30 dias some de vez, de
//! qualquer dono, com a subárvore, os mapas e o `map_tags`; o mais novo fica.

mod support;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use daidalos_server::modules::trash::{PgTrashRepository, PurgeReport, TrashService};
use daidalos_server::ports::Clock;
use sqlx::PgPool;
use support::{
    FakeClock, SupportError, TwoOwners, create_folder, create_map, json_request, send, two_owners,
};
use time::Duration;
use time::macros::datetime;
use uuid::Uuid;

type TestResult = Result<(), SupportError>;

/// O que foi para a lixeira de cada lado, guardado para conferir as linhas depois.
struct Trashed {
    folder_a: String,
    subfolder_a: String,
    carried_maps_a: Vec<String>,
    map_b: String,
    recent_map_a: String,
}

async fn trash(owners: &TwoOwners, token: &str, kind: &str, id: &str) -> TestResult {
    let request = json_request(Method::DELETE, &format!("/{kind}s/{id}"), Some(token), None)?;
    let reply = send(&owners.router, request).await?;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.body);
    Ok(())
}

async fn tag_map(pool: &PgPool, map: &str) -> TestResult {
    let tag_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tags (id, owner_id, name) SELECT $1, owner_id, 'masmorra' FROM maps WHERE id = $2",
    )
    .bind(tag_id)
    .bind(Uuid::parse_str(map)?)
    .execute(pool)
    .await?;
    sqlx::query("INSERT INTO map_tags (map_id, tag_id) VALUES ($1, $2)")
        .bind(Uuid::parse_str(map)?)
        .bind(tag_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// A pasta P de A com a subpasta S e um mapa em cada (o de S com tag): `(P, S, mapas)`.
async fn folder_tree_of_a(
    pool: &PgPool,
    owners: &TwoOwners,
) -> Result<(String, String, Vec<String>), SupportError> {
    let a = owners.token_a.as_str();
    let folder = create_folder(&owners.router, a, "Ravenloft", None).await?;
    let subfolder = create_folder(&owners.router, a, "Vilarejo", Some(&folder)).await?;
    let maps = vec![
        create_map(&owners.router, a, "Cripta", Some(&subfolder)).await?,
        create_map(&owners.router, a, "Torre", Some(&folder)).await?,
    ];
    tag_map(pool, &maps[0]).await?;
    Ok((folder, subfolder, maps))
}

/// No dia 0: A apaga a pasta P e B apaga um mapa. No dia 21: A apaga outro mapa.
/// O relógio para no dia 31.
async fn trash_on_both_sides(
    pool: &PgPool,
    owners: &TwoOwners,
    clock: &FakeClock,
) -> Result<Trashed, SupportError> {
    let (a, b) = (owners.token_a.as_str(), owners.token_b.as_str());
    let (folder_a, subfolder_a, carried_maps_a) = folder_tree_of_a(pool, owners).await?;
    let map_b = create_map(&owners.router, b, "Porto", None).await?;
    let recent_map_a = create_map(&owners.router, a, "Ponte de Tser", None).await?;
    trash(owners, a, "folder", &folder_a).await?;
    trash(owners, b, "map", &map_b).await?;
    clock.advance(Duration::days(21));
    trash(owners, a, "map", &recent_map_a).await?;
    clock.advance(Duration::days(10));
    let trashed = Trashed {
        folder_a,
        subfolder_a,
        carried_maps_a,
        map_b,
        recent_map_a,
    };
    Ok(trashed)
}

async fn exists(pool: &PgPool, table: &str, id: &str) -> Result<bool, SupportError> {
    let statement = format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = $1)");
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(statement))
        .bind(Uuid::parse_str(id)?)
        .fetch_one(pool)
        .await?)
}

async fn count_map_tags(pool: &PgPool) -> Result<i64, SupportError> {
    Ok(sqlx::query_scalar("SELECT count(*) FROM map_tags")
        .fetch_one(pool)
        .await?)
}

#[sqlx::test]
async fn purge_takes_old_items_of_every_owner_and_keeps_the_recent(pool: PgPool) -> TestResult {
    let clock = Arc::new(FakeClock::new(datetime!(2026-12-02 10:00 UTC)));
    let owners = two_owners(&pool, clock.clone()).await?;
    let trashed = trash_on_both_sides(&pool, &owners, &clock).await?;
    let service = TrashService::new(Arc::new(PgTrashRepository::new(pool.clone())));

    let report = service.purge_expired(clock.now()).await?;

    assert_eq!(
        report,
        PurgeReport {
            maps: 1,
            folders: 1
        }
    );
    for folder in [&trashed.folder_a, &trashed.subfolder_a] {
        assert!(!exists(&pool, "folders", folder).await?, "pasta {folder}");
    }
    for map in trashed.carried_maps_a.iter().chain([&trashed.map_b]) {
        assert!(!exists(&pool, "maps", map).await?, "mapa {map}");
    }
    assert_eq!(count_map_tags(&pool).await?, 0);
    assert!(exists(&pool, "maps", &trashed.recent_map_a).await?);
    Ok(())
}

#[sqlx::test]
async fn a_second_round_finds_nothing_left(pool: PgPool) -> TestResult {
    let clock = Arc::new(FakeClock::new(datetime!(2026-12-02 10:00 UTC)));
    let owners = two_owners(&pool, clock.clone()).await?;
    trash_on_both_sides(&pool, &owners, &clock).await?;
    let service = TrashService::new(Arc::new(PgTrashRepository::new(pool.clone())));
    service.purge_expired(clock.now()).await?;

    let again = service.purge_expired(clock.now()).await?;

    assert!(again.is_empty(), "{again:?}");
    Ok(())
}
