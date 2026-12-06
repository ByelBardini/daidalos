use daidalos_api::library::MapId;
use daidalos_api::maps::{MapListQuery, MapScope, MapSort, SaveMapDocumentRequest, SearchText};
use daidalos_api::trash::{RestoredTo, TrashKind};
use daidalos_core::document::{DocumentName, MapDocument};

use super::*;
use crate::test_support::{CannedHttpServer, closed_server_url};

const SAVED_SUMMARY_BODY: &str = r##"{"id":"m1","name":"Cripta do Rei Afogado","folder_id":null,"doc_version":4,"created_at":1000,"updated_at":3000,"tags":[],"preview":{"background":"#d9cfb8","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true}}}"##;

const MAP_LIST_BODY: &str = r##"{"maps":[{"id":"m1","name":"Cripta do Rei Afogado","folder_id":null,"doc_version":1,"created_at":1000,"updated_at":2000,"tags":[],"preview":{"background":"#d9cfb8","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true}}}]}"##;

fn repository_for(server: &CannedHttpServer) -> RemoteLibraryRepository {
    RemoteLibraryRepository::new(server.url()).unwrap()
}

fn token() -> SessionToken {
    SessionToken::new("tok123")
}

fn search_cripta() -> MapListQuery {
    MapListQuery {
        scope: MapScope::Search(SearchText::new("cripta").unwrap()),
        sort: MapSort::Edited,
    }
}

async fn list_failure(status_line: &str, body: &str) -> LibraryFailure {
    let server = CannedHttpServer::answering(status_line, body).await;
    let query = search_cripta();
    let answer = repository_for(&server).list_maps(&token(), &query).await;
    answer.unwrap_err()
}

#[tokio::test]
async fn list_maps_sends_the_query_string_and_the_bearer() {
    let server = CannedHttpServer::answering("200 OK", MAP_LIST_BODY).await;
    let query = search_cripta();
    repository_for(&server)
        .list_maps(&token(), &query)
        .await
        .unwrap();
    let request = server.received_request().await.to_ascii_lowercase();
    assert!(
        request.starts_with("get /maps?q=cripta&sort=edited "),
        "{request}"
    );
    assert!(
        request.contains("authorization: bearer tok123\r\n"),
        "{request}"
    );
}

#[tokio::test]
async fn list_maps_ok_returns_the_maps() {
    let server = CannedHttpServer::answering("200 OK", MAP_LIST_BODY).await;
    let query = search_cripta();
    let response = repository_for(&server)
        .list_maps(&token(), &query)
        .await
        .unwrap();
    assert_eq!(response.maps.len(), 1);
    assert_eq!(response.maps[0].id, MapId::new("m1"));
}

#[tokio::test]
async fn not_found_is_not_found() {
    let failure = list_failure("404 Not Found", r#"{"code":"NOT_FOUND"}"#).await;
    assert_eq!(failure, LibraryFailure::NotFound);
}

#[tokio::test]
async fn doc_version_conflict_is_version_conflict() {
    let body = r#"{"code":"DOC_VERSION_CONFLICT"}"#;
    let failure = list_failure("409 Conflict", body).await;
    assert_eq!(failure, LibraryFailure::VersionConflict);
}

#[tokio::test]
async fn tag_exists_is_tag_exists() {
    let failure = list_failure("409 Conflict", r#"{"code":"TAG_EXISTS"}"#).await;
    assert_eq!(failure, LibraryFailure::TagExists);
}

#[tokio::test]
async fn folder_too_deep_is_folder_too_deep() {
    let body = r#"{"code":"FOLDER_TOO_DEEP"}"#;
    let failure = list_failure("422 Unprocessable Entity", body).await;
    assert_eq!(failure, LibraryFailure::FolderTooDeep);
}

#[tokio::test]
async fn folder_into_itself_is_folder_into_itself() {
    let body = r#"{"code":"FOLDER_INTO_ITSELF"}"#;
    let failure = list_failure("422 Unprocessable Entity", body).await;
    assert_eq!(failure, LibraryFailure::FolderIntoItself);
}

#[tokio::test]
async fn unauthorized_is_unauthenticated() {
    let failure = list_failure("401 Unauthorized", "{}").await;
    assert_eq!(failure, LibraryFailure::Unauthenticated);
}

#[tokio::test]
async fn refusal_with_an_unhandled_code_is_unexpected() {
    let failure = list_failure("400 Bad Request", r#"{"code":"INVALID_BODY"}"#).await;
    assert_eq!(failure, LibraryFailure::Unexpected);
}

#[tokio::test]
async fn refusal_without_a_code_is_unexpected() {
    let failure = list_failure("500 Internal Server Error", "oops").await;
    assert_eq!(failure, LibraryFailure::Unexpected);
}

#[tokio::test]
async fn ok_with_a_body_outside_the_contract_is_unexpected() {
    let failure = list_failure("200 OK", "{}").await;
    assert_eq!(failure, LibraryFailure::Unexpected);
}

#[tokio::test]
async fn closed_port_is_offline() {
    let repository = RemoteLibraryRepository::new(closed_server_url()).unwrap();
    let failure = repository.list_tags(&token()).await.unwrap_err();
    assert_eq!(failure, LibraryFailure::Offline);
}

#[tokio::test]
async fn trash_map_with_no_content_is_ok() {
    let server = CannedHttpServer::answering("204 No Content", "").await;
    let id = MapId::new("m1");
    repository_for(&server)
        .trash_map(&token(), &id)
        .await
        .unwrap();
    let request = server.received_request().await.to_ascii_lowercase();
    assert!(request.starts_with("delete /maps/m1 "), "{request}");
}

#[tokio::test]
async fn restore_posts_to_the_kind_route_and_reads_where_it_went() {
    let server = CannedHttpServer::answering("200 OK", r#"{"restored_to":"root"}"#).await;
    let response = repository_for(&server)
        .restore(&token(), TrashKind::Folder, "f1")
        .await
        .unwrap();
    assert_eq!(response.restored_to, RestoredTo::Root);
    let request = server.received_request().await.to_ascii_lowercase();
    assert!(
        request.starts_with("post /trash/folder/f1/restore "),
        "{request}"
    );
}

fn save_cripta_at_version_3() -> SaveMapDocumentRequest {
    let name = DocumentName::new("Cripta do Rei Afogado").unwrap();
    SaveMapDocumentRequest::new(3, MapDocument::new(name))
}

async fn save_failure(status_line: &str, body: &str) -> LibraryFailure {
    let server = CannedHttpServer::answering(status_line, body).await;
    let request = save_cripta_at_version_3();
    let id = MapId::new("m1");
    let answer = repository_for(&server)
        .save_map_document(&token(), &id, &request)
        .await;
    answer.unwrap_err()
}

#[tokio::test]
async fn save_map_document_puts_the_version_and_the_document() {
    let server = CannedHttpServer::answering("200 OK", SAVED_SUMMARY_BODY).await;
    let request = save_cripta_at_version_3();
    let id = MapId::new("m1");
    let summary = repository_for(&server)
        .save_map_document(&token(), &id, &request)
        .await
        .unwrap();
    assert_eq!(summary.doc_version, 4);
    let received = server.received_request().await;
    let lower = received.to_ascii_lowercase();
    assert!(lower.starts_with("put /maps/m1/document "), "{received}");
    assert!(
        lower.contains("authorization: bearer tok123\r\n"),
        "{received}"
    );
    assert!(
        received.contains(r#"{"doc_version":3,"document":{"#),
        "{received}"
    );
    assert!(received.contains("Cripta do Rei Afogado"), "{received}");
}

#[tokio::test]
async fn save_with_a_stale_version_is_version_conflict() {
    let body = r#"{"code":"DOC_VERSION_CONFLICT"}"#;
    let failure = save_failure("409 Conflict", body).await;
    assert_eq!(failure, LibraryFailure::VersionConflict);
}

#[tokio::test]
async fn save_of_a_map_not_found_is_not_found() {
    let failure = save_failure("404 Not Found", r#"{"code":"NOT_FOUND"}"#).await;
    assert_eq!(failure, LibraryFailure::NotFound);
}

#[tokio::test]
async fn save_of_a_document_too_large_is_document_too_large() {
    let body = r#"{"code":"DOCUMENT_TOO_LARGE"}"#;
    let failure = save_failure("413 Payload Too Large", body).await;
    assert_eq!(failure, LibraryFailure::DocumentTooLarge);
}

#[tokio::test]
async fn save_without_a_valid_token_is_unauthenticated() {
    let failure = save_failure("401 Unauthorized", "{}").await;
    assert_eq!(failure, LibraryFailure::Unauthenticated);
}

#[tokio::test]
async fn save_to_a_closed_port_is_offline() {
    let repository = RemoteLibraryRepository::new(closed_server_url()).unwrap();
    let request = save_cripta_at_version_3();
    let id = MapId::new("m1");
    let answer = repository.save_map_document(&token(), &id, &request).await;
    assert_eq!(answer.unwrap_err(), LibraryFailure::Offline);
}

#[test]
fn only_the_screen_codes_have_their_own_failure() {
    assert_eq!(failure_for_code(LibraryErrorCode::NotFound), None);
    assert_eq!(failure_for_code(LibraryErrorCode::TooManyTags), None);
    assert_eq!(
        failure_for_code(LibraryErrorCode::FolderIntoItself),
        Some(LibraryFailure::FolderIntoItself)
    );
    assert_eq!(
        failure_for_code(LibraryErrorCode::DocumentTooLarge),
        Some(LibraryFailure::DocumentTooLarge)
    );
}
