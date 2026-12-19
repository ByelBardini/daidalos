use daidalos_api::library::{FolderId, MapId, UnixMillis};
use daidalos_api::maps::{MapPreview, MoveMapRequest, RenameMapRequest, SaveMapDocumentRequest};
use daidalos_core::document::{DocumentName, MapDocument, SchemaVersion};
use daidalos_core::library::MapName;

use super::*;
use crate::services::local_library::fixtures::{Library, START, library, new_folder, new_map};

async fn tavern(library: &Library) -> MapId {
    let created = library.maps.create(&new_map("Taverna", None)).await;
    created.unwrap().id
}

fn rename_to(name: &str, doc_version: u64) -> RenameMapRequest {
    RenameMapRequest {
        doc_version,
        name: MapName::new(name).unwrap(),
    }
}

fn document_named(name: &str) -> MapDocument {
    MapDocument::new(DocumentName::new(name).unwrap())
}

async fn tag_map(library: &Library, map: &MapId, name: &str) {
    sqlx::query("INSERT INTO tags (id, name, name_key, created_at) VALUES ('t1', ?, lower(?), 0)")
        .bind(name)
        .bind(name)
        .execute(library.database.pool())
        .await
        .unwrap();
    sqlx::query("INSERT INTO map_tags (map_id, tag_id) VALUES (?, 't1')")
        .bind(map.as_str())
        .execute(library.database.pool())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_new_map_is_at_version_1_with_the_default_document() {
    let library = library().await;

    let summary = library
        .maps
        .create(&new_map("Taverna", None))
        .await
        .unwrap();

    let opened = library.maps.open(&summary.id).await.unwrap();
    assert_eq!(summary.doc_version, 1);
    assert_eq!(summary.name.as_str(), "Taverna");
    assert_eq!(summary.folder_id, None);
    assert_eq!(summary.created_at, UnixMillis::new(START));
    assert_eq!(summary.updated_at, UnixMillis::new(START));
    assert_eq!(opened.document, document_named("Taverna"));
    assert_eq!(opened.summary, summary);
}

#[tokio::test]
async fn a_map_created_in_a_folder_stays_in_it() {
    let library = library().await;
    let folder = library
        .folders
        .create(&new_folder("Ravenloft", None))
        .await
        .unwrap();

    let summary = library
        .maps
        .create(&new_map("Cripta", Some(&folder.id)))
        .await
        .unwrap();

    let opened = library.maps.open(&summary.id).await.unwrap();
    assert_eq!(opened.summary.folder_id, Some(folder.id));
}

#[tokio::test]
async fn creating_in_a_folder_that_is_not_live_is_not_found() {
    let library = library().await;
    let folder = library
        .folders
        .create(&new_folder("Apagada", None))
        .await
        .unwrap();
    library.folders.trash(&folder.id).await.unwrap();

    for target in [folder.id, FolderId::new("nenhuma")] {
        let created = library.maps.create(&new_map("Cripta", Some(&target))).await;

        assert_eq!(created.unwrap_err(), LibraryFailure::NotFound, "{target}");
    }
}

#[tokio::test]
async fn saving_with_the_current_version_bumps_it_and_reads_back_equal() {
    let library = library().await;
    let id = tavern(&library).await;
    library.clock.advance(500);
    let request = SaveMapDocumentRequest::new(1, document_named("Estalagem"));

    let saved = library.maps.save_document(&id, &request).await.unwrap();

    let opened = library.maps.open(&id).await.unwrap();
    assert_eq!(saved.doc_version, 2);
    assert_eq!(saved.name.as_str(), "Estalagem");
    assert_eq!(saved.preview, MapPreview::of(&request.document));
    assert_eq!(saved.created_at, UnixMillis::new(START));
    assert_eq!(saved.updated_at, UnixMillis::new(START + 500));
    assert_eq!(opened.document, request.document);
    assert_eq!(opened.summary, saved);
}

#[tokio::test]
async fn saving_with_an_old_version_is_a_conflict_and_keeps_the_document() {
    let library = library().await;
    let id = tavern(&library).await;
    let first = SaveMapDocumentRequest::new(1, document_named("Estalagem"));
    library.maps.save_document(&id, &first).await.unwrap();
    let stale = SaveMapDocumentRequest::new(1, document_named("Outra"));

    let refused = library.maps.save_document(&id, &stale).await;

    let opened = library.maps.open(&id).await.unwrap();
    assert_eq!(refused.unwrap_err(), LibraryFailure::VersionConflict);
    assert_eq!(opened.document, first.document);
    assert_eq!(opened.summary.doc_version, 2);
}

#[tokio::test]
async fn a_document_stored_with_an_older_schema_opens_migrated() {
    let library = library().await;
    let id = tavern(&library).await;
    let old = r##"{"schema_version":1,"name":"Antiga","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8"}"##;
    sqlx::query("UPDATE maps SET document = ?, schema_version = 1")
        .bind(old)
        .execute(library.database.pool())
        .await
        .unwrap();

    let opened = library.maps.open(&id).await.unwrap();

    assert_eq!(opened.document.schema_version(), SchemaVersion::CURRENT);
    assert_eq!(opened.document.layers().len(), 1);
    assert_eq!(opened.summary.name.as_str(), "Antiga");
}

#[tokio::test]
async fn an_unreadable_document_is_unexpected() {
    let library = library().await;
    let id = tavern(&library).await;
    sqlx::query("UPDATE maps SET document = '{\"name\":\"Sem versão\"}'")
        .execute(library.database.pool())
        .await
        .unwrap();

    let opened = library.maps.open(&id).await;

    assert_eq!(opened.unwrap_err(), LibraryFailure::Storage);
}

#[tokio::test]
async fn renaming_with_the_current_version_renames_the_document() {
    let library = library().await;
    let id = tavern(&library).await;

    let renamed = library.maps.rename(&id, &rename_to("Estalagem", 1)).await;

    let opened = library.maps.open(&id).await.unwrap();
    assert_eq!(renamed.unwrap().doc_version, 2);
    assert_eq!(opened.document.name().as_str(), "Estalagem");
}

#[tokio::test]
async fn renaming_with_an_old_version_is_a_conflict_and_keeps_the_name() {
    let library = library().await;
    let id = tavern(&library).await;
    library
        .maps
        .rename(&id, &rename_to("Estalagem", 1))
        .await
        .unwrap();

    let refused = library.maps.rename(&id, &rename_to("Outra", 1)).await;

    let opened = library.maps.open(&id).await.unwrap();
    assert_eq!(refused.unwrap_err(), LibraryFailure::VersionConflict);
    assert_eq!(opened.summary.name.as_str(), "Estalagem");
}

#[tokio::test]
async fn moving_changes_the_folder_without_bumping_the_version() {
    let library = library().await;
    let id = tavern(&library).await;
    let folder = library
        .folders
        .create(&new_folder("Cidade", None))
        .await
        .unwrap();
    library.clock.advance(500);
    let into = MoveMapRequest {
        folder_id: Some(folder.id.clone()),
    };

    let moved = library.maps.move_to(&id, &into).await.unwrap();

    assert_eq!(moved.folder_id, Some(folder.id));
    assert_eq!(moved.doc_version, 1);
    assert_eq!(moved.updated_at, UnixMillis::new(START + 500));
    let back = MoveMapRequest { folder_id: None };
    assert_eq!(
        library.maps.move_to(&id, &back).await.unwrap().folder_id,
        None
    );
    assert_eq!(
        library.maps.open(&id).await.unwrap().summary.folder_id,
        None
    );
}

#[tokio::test]
async fn moving_into_a_folder_that_is_not_live_is_not_found_and_keeps_the_place() {
    let library = library().await;
    let id = tavern(&library).await;
    let into = MoveMapRequest {
        folder_id: Some(FolderId::new("nenhuma")),
    };

    let refused = library.maps.move_to(&id, &into).await;

    assert_eq!(refused.unwrap_err(), LibraryFailure::NotFound);
    assert_eq!(
        library.maps.open(&id).await.unwrap().summary.folder_id,
        None
    );
}

#[tokio::test]
async fn duplicating_copies_document_folder_and_tags_under_a_copy_name() {
    let library = library().await;
    let id = tavern(&library).await;
    tag_map(&library, &id, "Cidade").await;
    library
        .maps
        .rename(&id, &rename_to("Taverna", 1))
        .await
        .unwrap();

    let copy = library.maps.duplicate(&id).await.unwrap();

    let opened = library.maps.open(&copy.id).await.unwrap();
    assert_ne!(copy.id, id);
    assert_eq!(copy.name.as_str(), "Taverna (cópia)");
    assert_eq!(copy.doc_version, 1);
    assert_eq!(copy.folder_id, None);
    assert_eq!(copy.tags.len(), 1);
    assert_eq!(copy.tags[0].name.as_str(), "Cidade");
    assert_eq!(opened.summary, copy);
    assert_eq!(opened.document, document_named("Taverna (cópia)"));
}

#[tokio::test]
async fn duplicating_an_untagged_map_gives_a_copy_without_tags() {
    let library = library().await;
    let id = tavern(&library).await;

    let copy = library.maps.duplicate(&id).await.unwrap();

    assert!(copy.tags.is_empty(), "{:?}", copy.tags);
}

async fn assert_every_call_is_not_found(library: &Library, id: &MapId) {
    let maps = &library.maps;
    let save = SaveMapDocumentRequest::new(1, document_named("Outra"));
    let place = MoveMapRequest { folder_id: None };
    let failures = [
        maps.open(id).await.err(),
        maps.rename(id, &rename_to("Outra", 1)).await.err(),
        maps.save_document(id, &save).await.err(),
        maps.move_to(id, &place).await.err(),
        maps.duplicate(id).await.err(),
        maps.trash(id).await.err(),
    ];
    assert_eq!(failures, [Some(LibraryFailure::NotFound); 6], "{id}");
}

#[tokio::test]
async fn an_unknown_id_is_not_found_by_every_call() {
    let library = library().await;

    assert_every_call_is_not_found(&library, &MapId::new("nenhum")).await;
}

#[tokio::test]
async fn a_trashed_map_is_not_found_and_keeps_its_row_marked() {
    let library = library().await;
    let id = tavern(&library).await;
    library.clock.advance(500);

    library.maps.trash(&id).await.unwrap();

    assert_every_call_is_not_found(&library, &id).await;
    let marks: (i64, Option<String>) = sqlx::query_as("SELECT deleted_at, trash_root_id FROM maps")
        .fetch_one(library.database.pool())
        .await
        .unwrap();
    assert_eq!(marks, (START + 500, None));
}

#[tokio::test]
async fn all_ids_lists_the_live_and_the_trashed_maps() {
    let library = library().await;
    let live = tavern(&library).await;
    let trashed = tavern(&library).await;
    library.maps.trash(&trashed).await.unwrap();

    let mut ids = library.maps.all_ids().await.unwrap();

    ids.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    assert_eq!(ids, vec![live, trashed]);
}
