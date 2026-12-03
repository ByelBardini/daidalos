use daidalos_api::auth::{SessionUser, UserRole};
use daidalos_api::folders::{FolderListResponse, FolderSummary};
use daidalos_api::library::UnixMillis;
use daidalos_api::maps::{MapListQuery, MapListResponse, MapPreview, MapScope, MapSummary};
use daidalos_api::tags::TagListResponse;
use daidalos_api::trash::{RestoreResponse, TrashKind, TrashListResponse};
use daidalos_core::document::MapDocument;
use dioxus::core::{RuntimeGuard, ScopeId, VNode, VirtualDom};
use dioxus::prelude::Element;

use super::*;
use crate::services::CredentialStore;
use crate::state::{LibraryNotice, LoadState, SessionPhase, SignedOutNotice};
use crate::test_support::{
    InMemoryCredentialStore, LibraryCall, ScriptedAuthApi, ScriptedLibraryRepository,
};

struct DriverFixture {
    driver: LibraryDriver,
    repository: Arc<ScriptedLibraryRepository>,
    store: Arc<InMemoryCredentialStore>,
    phase: Signal<SessionPhase>,
    view: Signal<LibraryView>,
    _runtime: RuntimeGuard,
    _dom: VirtualDom,
}

fn empty_app() -> Element {
    VNode::empty()
}

fn token() -> SessionToken {
    SessionToken::new("guardado")
}

fn signed_in() -> SessionPhase {
    SessionPhase::SignedIn {
        user: SessionUser {
            id: String::from("1"),
            username: String::from("mestre"),
            role: UserRole::Admin,
        },
        token: token(),
        remember: true,
    }
}

impl DriverFixture {
    fn new(repository: ScriptedLibraryRepository) -> Self {
        // O `Signal` só nasce e só é escrito dentro de um runtime do Dioxus.
        let dom = VirtualDom::new(empty_app);
        let runtime = RuntimeGuard::new(dom.runtime());
        let phase = dom.in_scope(ScopeId::ROOT, || Signal::new(signed_in()));
        let view = dom.in_scope(ScopeId::ROOT, || Signal::new(LibraryView::default()));
        let store = Arc::new(InMemoryCredentialStore::default());
        store.save(&token()).unwrap();
        let session =
            SessionDriver::new(Arc::new(ScriptedAuthApi::default()), store.clone(), phase);
        let repository = Arc::new(repository);
        let driver = LibraryDriver::new(repository.clone(), session, view);
        Self {
            driver,
            repository,
            store,
            phase,
            view,
            _runtime: runtime,
            _dom: dom,
        }
    }

    fn view(&self) -> LibraryView {
        self.view.peek().clone()
    }

    fn calls(&self) -> Vec<LibraryCall> {
        self.repository.calls()
    }

    fn count(&self, wanted: fn(&LibraryCall) -> bool) -> usize {
        self.calls().iter().filter(|call| wanted(call)).count()
    }
}

fn map(id: &str, name: &str) -> MapSummary {
    let name = MapName::new(name).unwrap();
    MapSummary {
        id: MapId::new(id),
        preview: MapPreview::of(&MapDocument::new(name.clone())),
        name,
        folder_id: Some(FolderId::new("A")),
        doc_version: 3,
        created_at: UnixMillis::new(0),
        updated_at: UnixMillis::new(0),
        tags: Vec::new(),
    }
}

fn folders() -> FolderListResponse {
    let folder = FolderSummary {
        id: FolderId::new("A"),
        parent_id: None,
        name: FolderName::new("Campanha").unwrap(),
        map_count: 1,
        folder_count: 0,
    };
    FolderListResponse {
        folders: vec![folder],
        root_map_count: 0,
    }
}

fn tag(id: &str, name: &str) -> TagSummary {
    TagSummary {
        id: TagId::new(id),
        name: TagName::new(name).unwrap(),
        map_count: 1,
    }
}

fn tags() -> TagListResponse {
    TagListResponse {
        tags: vec![tag("t1", "masmorra")],
    }
}

/// Uma leitura completa do painel e da lista com os mapas dados.
trait WithFetch {
    fn with_fetch(self, maps: Vec<MapSummary>) -> Self;
}

impl WithFetch for ScriptedLibraryRepository {
    fn with_fetch(self, maps: Vec<MapSummary>) -> Self {
        self.with_list_folders(Ok(folders()))
            .with_list_tags(Ok(tags()))
            .with_list_maps(Ok(MapListResponse { maps }))
    }
}

fn folder_a() -> LibraryPlace {
    LibraryPlace::Folder(Some(FolderId::new("A")))
}

fn is_list_maps(call: &LibraryCall) -> bool {
    matches!(call, LibraryCall::ListMaps(_))
}

/// O driver com a pasta A aberta e o mapa `m1` na grade.
/// `script` enche as filas depois da leitura da abertura.
async fn opened_at_a(
    script: impl FnOnce(ScriptedLibraryRepository) -> ScriptedLibraryRepository,
) -> DriverFixture {
    let opening = ScriptedLibraryRepository::default().with_fetch(vec![map("m1", "Cripta")]);
    let fixture = DriverFixture::new(script(opening));
    fixture.driver.open(folder_a()).await;
    fixture
}

fn assert_session_ended(fixture: &DriverFixture) {
    let notice = Some(SignedOutNotice::SessionEnded);
    assert_eq!(*fixture.phase.peek(), SessionPhase::SignedOut { notice });
    assert_eq!(fixture.store.load().unwrap(), None);
}

#[tokio::test]
async fn opening_a_folder_reads_the_panel_and_its_maps() {
    let fixture = opened_at_a(|script| script).await;
    let query = MapListQuery {
        scope: MapScope::Folder(Some(FolderId::new("A"))),
        sort: MapSort::Edited,
    };
    let expected = vec![
        LibraryCall::ListFolders,
        LibraryCall::ListTags,
        LibraryCall::ListMaps(query),
    ];
    assert_eq!(fixture.calls(), expected);
    let view = fixture.view();
    assert_eq!(view.load, LoadState::Ready);
    assert_eq!(view.maps, vec![map("m1", "Cripta")]);
    assert_eq!(view.folders, folders());
}

#[tokio::test]
async fn opening_the_trash_reads_the_trash() {
    let trash = TrashListResponse {
        items: vec![trash_item()],
    };
    let repository = ScriptedLibraryRepository::default()
        .with_list_folders(Ok(folders()))
        .with_list_tags(Ok(tags()))
        .with_list_trash(Ok(trash));
    let fixture = DriverFixture::new(repository);
    fixture.driver.open(LibraryPlace::Trash).await;
    assert_eq!(fixture.calls().last(), Some(&LibraryCall::ListTrash));
    assert_eq!(fixture.view().trash, vec![trash_item()]);
}

#[tokio::test]
async fn stale_rename_warns_keeps_the_maps_and_rereads() {
    let fixture = opened_at_a(|script| {
        script
            .with_rename_map(Err(LibraryFailure::VersionConflict))
            .with_fetch(vec![map("m1", "Cripta")])
    })
    .await;
    let name = MapName::new("Cripta nova").unwrap();
    let answer = fixture.driver.rename_map(&MapId::new("m1"), 3, name).await;
    assert_eq!(answer, Err(LibraryFailure::VersionConflict));
    let view = fixture.view();
    assert_eq!(view.notice, Some(LibraryNotice::VersionConflict));
    assert_eq!(view.maps, vec![map("m1", "Cripta")]);
    assert_eq!(fixture.count(is_list_maps), 2);
}

#[tokio::test]
async fn trashing_a_map_rereads_the_maps() {
    let fixture = opened_at_a(|script| script.with_trash_map(Ok(())).with_fetch(Vec::new())).await;
    let item = LibraryItem::Map(MapId::new("m1"));
    assert_eq!(fixture.driver.trash_item(&item).await, Ok(()));
    assert_eq!(fixture.count(is_list_maps), 2);
    assert_eq!(fixture.view().maps, []);
    assert_eq!(fixture.view().notice, None);
}

#[tokio::test]
async fn failed_duplicate_warns_without_rereading() {
    let fixture =
        opened_at_a(|script| script.with_duplicate_map(Err(LibraryFailure::Offline))).await;
    let answer = fixture.driver.duplicate(&MapId::new("m1")).await;
    assert_eq!(answer, Err(LibraryFailure::Offline));
    let notice = LibraryNotice::ActionFailed {
        action: LibraryAction::DuplicateMap,
        failure: LibraryFailure::Offline,
    };
    assert_eq!(fixture.view().notice, Some(notice));
    assert_eq!(fixture.view().maps, vec![map("m1", "Cripta")]);
    assert_eq!(fixture.count(is_list_maps), 1);
}

fn tag_calls(calls: &[LibraryCall]) -> Vec<LibraryCall> {
    let tagging = |call: &&LibraryCall| {
        matches!(
            call,
            LibraryCall::CreateTag(_) | LibraryCall::SetMapTags(..) | LibraryCall::ListTags
        )
    };
    calls.iter().filter(tagging).cloned().collect()
}

fn names(texts: &[&str]) -> Vec<TagName> {
    texts
        .iter()
        .map(|text| TagName::new(text).unwrap())
        .collect()
}

fn set_tags_call(ids: &[&str]) -> LibraryCall {
    let ids = ids.iter().map(|id| TagId::new(*id)).collect();
    LibraryCall::SetMapTags(MapId::new("m1"), SetMapTagsRequest::new(ids).unwrap())
}

fn create_tag_call(name: &str) -> LibraryCall {
    LibraryCall::CreateTag(CreateTagRequest {
        name: TagName::new(name).unwrap(),
    })
}

#[tokio::test]
async fn set_tags_creates_only_the_new_tag_and_sends_both_ids() {
    let fixture = opened_at_a(|script| {
        script
            .with_create_tag(Ok(tag("t2", "nova")))
            .with_set_map_tags(Ok(map("m1", "Cripta")))
            .with_fetch(vec![map("m1", "Cripta")])
    })
    .await;
    let chosen = names(&["Masmorra", "nova", "NOVA"]);
    assert_eq!(
        fixture.driver.set_tags(&MapId::new("m1"), &chosen).await,
        Ok(())
    );
    let after_open = fixture.calls().split_off(3);
    let expected = vec![
        create_tag_call("nova"),
        set_tags_call(&["t1", "t2"]),
        LibraryCall::ListTags,
    ];
    assert_eq!(tag_calls(&after_open), expected);
}

#[tokio::test]
async fn set_tags_uses_the_tag_another_window_created() {
    let listed = TagListResponse {
        tags: vec![tag("t1", "masmorra"), tag("t9", "nova")],
    };
    let fixture = opened_at_a(|script| {
        script
            .with_create_tag(Err(LibraryFailure::TagExists))
            .with_list_tags(Ok(listed))
            .with_set_map_tags(Ok(map("m1", "Cripta")))
            .with_fetch(Vec::new())
    })
    .await;
    assert_eq!(
        fixture
            .driver
            .set_tags(&MapId::new("m1"), &names(&["nova"]))
            .await,
        Ok(())
    );
    let after_open = fixture.calls().split_off(3);
    let expected = [
        create_tag_call("nova"),
        LibraryCall::ListTags,
        set_tags_call(&["t9"]),
    ];
    assert_eq!(tag_calls(&after_open)[..3], expected[..]);
}

fn trash_item() -> TrashItem {
    TrashItem {
        kind: TrashKind::Map,
        id: String::from("m7"),
        name: String::from("Ponte de Tser"),
        origin: Some(String::from("Estradas")),
        deleted_at: UnixMillis::new(0),
        purge_at: UnixMillis::new(1),
        preview: None,
        contents: None,
    }
}

#[tokio::test]
async fn restore_to_root_warns_with_the_item_and_its_origin() {
    let restored = RestoreResponse {
        restored_to: RestoredTo::Root,
    };
    let fixture =
        opened_at_a(|script| script.with_restore(Ok(restored)).with_fetch(Vec::new())).await;
    assert_eq!(fixture.driver.restore(&trash_item()).await, Ok(()));
    let notice = LibraryNotice::RestoredToRoot {
        name: String::from("Ponte de Tser"),
        origin: Some(String::from("Estradas")),
    };
    assert_eq!(fixture.view().notice, Some(notice));
    let restore = LibraryCall::Restore(TrashKind::Map, String::from("m7"));
    assert!(fixture.calls().contains(&restore));
}

#[tokio::test]
async fn unauthenticated_action_ends_the_session() {
    let fixture =
        opened_at_a(|script| script.with_purge(Err(LibraryFailure::Unauthenticated))).await;
    let answer = fixture.driver.purge(&trash_item()).await;
    assert_eq!(answer, Err(LibraryFailure::Unauthenticated));
    assert_session_ended(&fixture);
}

#[tokio::test]
async fn unauthenticated_read_ends_the_session() {
    let repository = ScriptedLibraryRepository::default()
        .with_list_folders(Err(LibraryFailure::Unauthenticated));
    let fixture = DriverFixture::new(repository);
    fixture.driver.open(folder_a()).await;
    assert_session_ended(&fixture);
    let failed = LoadState::Failed(LibraryFailure::Unauthenticated);
    assert_eq!(fixture.view().load, failed);
}

#[tokio::test]
async fn without_a_session_nothing_is_called() {
    let fixture = DriverFixture::new(ScriptedLibraryRepository::default());
    fixture.driver.session.expire();
    let answer = fixture.driver.empty_trash().await;
    assert_eq!(answer, Err(LibraryFailure::Unauthenticated));
    assert_eq!(fixture.calls(), []);
}

#[tokio::test]
async fn create_map_is_born_in_the_open_folder_and_returns_its_id() {
    let fixture = opened_at_a(|script| {
        script
            .with_create_map(Ok(map("m2", "Novo mapa")))
            .with_fetch(Vec::new())
    })
    .await;
    let name = MapName::new("Novo mapa").unwrap();
    let created = fixture.driver.create_map(name.clone()).await;
    assert_eq!(created, Ok(MapId::new("m2")));
    let request = CreateMapRequest {
        name,
        folder_id: Some(FolderId::new("A")),
    };
    assert!(fixture.calls().contains(&LibraryCall::CreateMap(request)));
}

#[tokio::test]
async fn moving_a_folder_sends_the_new_parent() {
    let fixture = opened_at_a(|script| {
        script
            .with_update_folder(Ok(folders().folders[0].clone()))
            .with_fetch(Vec::new())
    })
    .await;
    let item = LibraryItem::Folder(FolderId::new("A"));
    assert_eq!(fixture.driver.move_item(&item, None).await, Ok(()));
    let request = UpdateFolderRequest::new(None, Some(None)).unwrap();
    let call = LibraryCall::UpdateFolder(FolderId::new("A"), request);
    assert!(fixture.calls().contains(&call));
}

#[tokio::test]
async fn deleting_the_open_tag_goes_back_to_the_library() {
    let repository = ScriptedLibraryRepository::default()
        .with_fetch(Vec::new())
        .with_delete_tag(Ok(()))
        .with_fetch(Vec::new());
    let fixture = DriverFixture::new(repository);
    fixture
        .driver
        .open(LibraryPlace::Tag(TagId::new("t1")))
        .await;
    assert_eq!(fixture.driver.delete_tag(&TagId::new("t1")).await, Ok(()));
    assert_eq!(fixture.view().place, LibraryPlace::Folder(None));
    assert_eq!(fixture.view().load, LoadState::Ready);
}
