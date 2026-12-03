use std::sync::Arc;

use daidalos_core::library::FolderName;
use time::OffsetDateTime;
use time::macros::datetime;

use super::*;
use crate::test_support::{FakeClock, InMemoryFolderRepository, SequentialIds, StoredFolder};

const NOW: OffsetDateTime = datetime!(2026-12-02 10:00 UTC);
const OWNER: Uuid = Uuid::from_u128(500);

struct Fixture {
    service: FoldersService,
    repository: Arc<InMemoryFolderRepository>,
}

fn fixture() -> Fixture {
    let repository = Arc::new(InMemoryFolderRepository::default());
    let service = FoldersService::new(
        repository.clone(),
        Arc::new(SequentialIds::default()),
        Arc::new(FakeClock::new(NOW)),
    );
    Fixture {
        service,
        repository,
    }
}

fn create_request(name: &str, parent: Option<&FolderId>) -> CreateFolderRequest {
    CreateFolderRequest {
        name: FolderName::new(name).unwrap(),
        parent_id: parent.cloned(),
    }
}

impl Fixture {
    async fn create(&self, name: &str, parent: Option<&FolderId>) -> FolderSummary {
        let request = create_request(name, parent);
        self.service.create(OWNER, &request).await.unwrap()
    }

    async fn chain(&self, levels: usize) -> Vec<FolderId> {
        let mut ids: Vec<FolderId> = Vec::new();
        for level in 0..levels {
            let created = self.create(&format!("Nível {level}"), ids.last()).await;
            ids.push(created.id);
        }
        ids
    }

    fn stored(&self, id: &FolderId) -> StoredFolder {
        let stored = self.repository.stored();
        let found = stored
            .iter()
            .find(|row| row.folder.id.to_string() == id.as_str());
        found.cloned().unwrap()
    }
}

#[tokio::test]
async fn creates_at_the_root_and_inside_a_child() {
    let fixture = fixture();

    let top = fixture.create("Ravenloft", None).await;
    let child = fixture.create("Barovia", Some(&top.id)).await;

    assert_eq!(top.parent_id, None);
    assert_eq!(child.parent_id, Some(top.id.clone()));
    let listed = fixture.service.list(OWNER).await.unwrap();
    assert_eq!(listed.folders.len(), 2);
    assert_eq!(listed.folders[0].folder_count, 1);
}

#[tokio::test]
async fn creating_at_level_17_is_too_deep_and_saves_nothing() {
    let fixture = fixture();
    let ids = fixture.chain(16).await;

    let request = create_request("Fundo demais", ids.last());
    let error = fixture.service.create(OWNER, &request).await.unwrap_err();

    assert!(matches!(error, FoldersError::TooDeep { depth: 17, .. }));
    assert_eq!(fixture.repository.stored().len(), 16);
}

#[tokio::test]
async fn moving_a_folder_into_its_grandchild_is_into_itself() {
    let fixture = fixture();
    let ids = fixture.chain(3).await;

    let request = UpdateFolderRequest::new(None, Some(Some(ids[2].clone()))).unwrap();
    let error = fixture.service.update(OWNER, &ids[0], &request).await;

    assert!(matches!(error, Err(FoldersError::IntoItself { .. })));
    assert_eq!(fixture.stored(&ids[0]).folder.parent_id, None);
}

#[tokio::test]
async fn renaming_keeps_the_parent() {
    let fixture = fixture();
    let ids = fixture.chain(2).await;
    let name = FolderName::new("Castelo").unwrap();

    let request = UpdateFolderRequest::new(Some(name), None).unwrap();
    let renamed = fixture
        .service
        .update(OWNER, &ids[1], &request)
        .await
        .unwrap();

    assert_eq!(renamed.name.as_str(), "Castelo");
    assert_eq!(renamed.parent_id, Some(ids[0].clone()));
    assert_eq!(fixture.stored(&ids[1]).folder.name.as_str(), "Castelo");
}

#[tokio::test]
async fn trashing_takes_the_subtree_with_the_same_trash_root() {
    let fixture = fixture();
    let ids = fixture.chain(3).await;

    fixture.service.trash(OWNER, &ids[0]).await.unwrap();

    let root = fixture.stored(&ids[0]);
    assert_eq!((root.deleted_at, root.trash_root_id), (Some(NOW), None));
    for below in &ids[1..] {
        let stored = fixture.stored(below);
        let marks = (stored.deleted_at, stored.trash_root_id);
        assert_eq!(marks, (Some(NOW), Some(root.folder.id)));
    }
}

#[tokio::test]
async fn trashed_folders_leave_the_list() {
    let fixture = fixture();
    let ids = fixture.chain(2).await;

    fixture.service.trash(OWNER, &ids[0]).await.unwrap();

    let listed = fixture.service.list(OWNER).await.unwrap();
    assert_eq!(listed.folders, Vec::new());
}

#[tokio::test]
async fn another_owner_cannot_touch_the_folder() {
    let fixture = fixture();
    let top = fixture.create("Ravenloft", None).await;
    let stranger = Uuid::from_u128(501);

    let trashed = fixture.service.trash(stranger, &top.id).await;
    let request = create_request("Intrusa", Some(&top.id));
    let created = fixture.service.create(stranger, &request).await;

    assert!(matches!(trashed, Err(FoldersError::NotFound { .. })));
    assert!(matches!(created, Err(FoldersError::NotFound { .. })));
    assert_eq!(fixture.stored(&top.id).deleted_at, None);
}

#[tokio::test]
async fn trashing_twice_is_not_found() {
    let fixture = fixture();
    let top = fixture.create("Ravenloft", None).await;
    fixture.service.trash(OWNER, &top.id).await.unwrap();

    let again = fixture.service.trash(OWNER, &top.id).await;

    assert!(matches!(again, Err(FoldersError::NotFound { .. })));
}
