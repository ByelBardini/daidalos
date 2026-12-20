//! [`LibraryRepository`] de respostas em fila por método, para o estado e as telas.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::oneshot;

use daidalos_api::folders::{
    CreateFolderRequest, FolderListResponse, FolderSummary, UpdateFolderRequest,
};
use daidalos_api::library::{FolderId, MapId, TagId};
use daidalos_api::maps::{
    CreateMapRequest, MapListQuery, MapListResponse, MapResponse, MapSummary, MoveMapRequest,
    RenameMapRequest, SaveMapDocumentRequest, SetMapTagsRequest,
};
use daidalos_api::tags::{CreateTagRequest, RenameTagRequest, TagListResponse, TagSummary};
use daidalos_api::trash::{RestoreResponse, TrashKind, TrashListResponse};

use super::lock;
use crate::services::{LibraryFailure, LibraryFuture, LibraryRepository};

/// Uma chamada recebida pelo [`ScriptedLibraryRepository`], com o que ela levou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LibraryCall {
    ListMaps(MapListQuery),
    CreateMap(CreateMapRequest),
    GetMap(MapId),
    RenameMap(MapId, RenameMapRequest),
    /// O mapa e o `doc_version` enviado (o documento não é `Eq`).
    SaveMapDocument(MapId, u64),
    MoveMap(MapId, MoveMapRequest),
    DuplicateMap(MapId),
    TrashMap(MapId),
    ListFolders,
    CreateFolder(CreateFolderRequest),
    UpdateFolder(FolderId, UpdateFolderRequest),
    TrashFolder(FolderId),
    ListTags,
    CreateTag(CreateTagRequest),
    RenameTag(TagId, RenameTagRequest),
    DeleteTag(TagId),
    SetMapTags(MapId, SetMapTagsRequest),
    ListTrash,
    Restore(TrashKind, String),
    Purge(TrashKind, String),
    EmptyTrash,
}

type AnswerQueue<T> = Mutex<VecDeque<Result<T, LibraryFailure>>>;

// Uma fila tipada por método e o `with_<método>` que a enche, sem repetir 20 vezes
// o mesmo par campo + construtor.
macro_rules! scripted_queues {
    ($($queue:ident: $answer:ty => $with:ident;)*) => {
        /// Fila vazia responde `Unexpected`; `calls()` traz as chamadas na ordem.
        #[derive(Debug, Default)]
        pub(crate) struct ScriptedLibraryRepository {
            $($queue: AnswerQueue<$answer>,)*
            calls: Mutex<Vec<LibraryCall>>,
            save_gate: Mutex<Option<oneshot::Receiver<()>>>,
            stamp: AtomicU64,
        }

        impl ScriptedLibraryRepository {
            $(pub(crate) fn $with(self, answer: Result<$answer, LibraryFailure>) -> Self {
                lock(&self.$queue).push_back(answer);
                self
            })*
        }
    };
}

scripted_queues! {
    list_maps: MapListResponse => with_list_maps;
    create_map: MapSummary => with_create_map;
    get_map: MapResponse => with_get_map;
    rename_map: MapSummary => with_rename_map;
    save_map_document: MapSummary => with_save_map_document;
    move_map: MapSummary => with_move_map;
    duplicate_map: MapSummary => with_duplicate_map;
    trash_map: () => with_trash_map;
    list_folders: FolderListResponse => with_list_folders;
    create_folder: FolderSummary => with_create_folder;
    update_folder: FolderSummary => with_update_folder;
    trash_folder: () => with_trash_folder;
    list_tags: TagListResponse => with_list_tags;
    create_tag: TagSummary => with_create_tag;
    rename_tag: TagSummary => with_rename_tag;
    delete_tag: () => with_delete_tag;
    set_map_tags: MapSummary => with_set_map_tags;
    list_trash: TrashListResponse => with_list_trash;
    restore: RestoreResponse => with_restore;
    purge: () => with_purge;
    empty_trash: () => with_empty_trash;
}

impl ScriptedLibraryRepository {
    /// A próxima gravação só responde depois de `gate` abrir.
    pub(crate) fn holding_next_save(self, gate: oneshot::Receiver<()>) -> Self {
        *lock(&self.save_gate) = Some(gate);
        self
    }

    /// O próximo `change_stamp` devolve `stamp`, como depois de uma gravação
    /// de fora. A leitura do selo não entra em `calls()`.
    pub(crate) fn set_change_stamp(&self, stamp: u64) {
        self.stamp.store(stamp, Ordering::SeqCst);
    }

    pub(crate) fn calls(&self) -> Vec<LibraryCall> {
        lock(&self.calls).clone()
    }

    fn answer<'a, T: Send + 'a>(
        &self,
        call: LibraryCall,
        queue: &AnswerQueue<T>,
    ) -> LibraryFuture<'a, T> {
        lock(&self.calls).push(call);
        let answer = lock(queue)
            .pop_front()
            .unwrap_or(Err(LibraryFailure::Unexpected));
        Box::pin(async move { answer })
    }
}

impl LibraryRepository for ScriptedLibraryRepository {
    fn change_stamp(&self) -> LibraryFuture<'_, u64> {
        let stamp = self.stamp.load(Ordering::SeqCst);
        Box::pin(async move { Ok(stamp) })
    }

    fn list_maps<'a>(&'a self, query: &'a MapListQuery) -> LibraryFuture<'a, MapListResponse> {
        self.answer(LibraryCall::ListMaps(query.clone()), &self.list_maps)
    }

    fn create_map<'a>(&'a self, request: &'a CreateMapRequest) -> LibraryFuture<'a, MapSummary> {
        self.answer(LibraryCall::CreateMap(request.clone()), &self.create_map)
    }

    fn get_map<'a>(&'a self, id: &'a MapId) -> LibraryFuture<'a, MapResponse> {
        self.answer(LibraryCall::GetMap(id.clone()), &self.get_map)
    }

    fn rename_map<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a RenameMapRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        let call = LibraryCall::RenameMap(id.clone(), request.clone());
        self.answer(call, &self.rename_map)
    }

    fn save_map_document<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a SaveMapDocumentRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        let call = LibraryCall::SaveMapDocument(id.clone(), request.doc_version);
        let gate = lock(&self.save_gate).take();
        let answer = self.answer(call, &self.save_map_document);
        let Some(gate) = gate else { return answer };
        Box::pin(async move {
            // Abrir o portão e largá-lo dão no mesmo: segue a resposta.
            let _ = gate.await;
            answer.await
        })
    }

    fn move_map<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a MoveMapRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        let call = LibraryCall::MoveMap(id.clone(), request.clone());
        self.answer(call, &self.move_map)
    }

    fn duplicate_map<'a>(&'a self, id: &'a MapId) -> LibraryFuture<'a, MapSummary> {
        self.answer(LibraryCall::DuplicateMap(id.clone()), &self.duplicate_map)
    }

    fn trash_map<'a>(&'a self, id: &'a MapId) -> LibraryFuture<'a, ()> {
        self.answer(LibraryCall::TrashMap(id.clone()), &self.trash_map)
    }

    fn list_folders(&self) -> LibraryFuture<'_, FolderListResponse> {
        self.answer(LibraryCall::ListFolders, &self.list_folders)
    }

    fn create_folder<'a>(
        &'a self,
        request: &'a CreateFolderRequest,
    ) -> LibraryFuture<'a, FolderSummary> {
        self.answer(
            LibraryCall::CreateFolder(request.clone()),
            &self.create_folder,
        )
    }

    fn update_folder<'a>(
        &'a self,
        id: &'a FolderId,
        request: &'a UpdateFolderRequest,
    ) -> LibraryFuture<'a, FolderSummary> {
        let call = LibraryCall::UpdateFolder(id.clone(), request.clone());
        self.answer(call, &self.update_folder)
    }

    fn trash_folder<'a>(&'a self, id: &'a FolderId) -> LibraryFuture<'a, ()> {
        self.answer(LibraryCall::TrashFolder(id.clone()), &self.trash_folder)
    }

    fn list_tags(&self) -> LibraryFuture<'_, TagListResponse> {
        self.answer(LibraryCall::ListTags, &self.list_tags)
    }

    fn create_tag<'a>(&'a self, request: &'a CreateTagRequest) -> LibraryFuture<'a, TagSummary> {
        self.answer(LibraryCall::CreateTag(request.clone()), &self.create_tag)
    }

    fn rename_tag<'a>(
        &'a self,
        id: &'a TagId,
        request: &'a RenameTagRequest,
    ) -> LibraryFuture<'a, TagSummary> {
        let call = LibraryCall::RenameTag(id.clone(), request.clone());
        self.answer(call, &self.rename_tag)
    }

    fn delete_tag<'a>(&'a self, id: &'a TagId) -> LibraryFuture<'a, ()> {
        self.answer(LibraryCall::DeleteTag(id.clone()), &self.delete_tag)
    }

    fn set_map_tags<'a>(
        &'a self,
        id: &'a MapId,
        request: &'a SetMapTagsRequest,
    ) -> LibraryFuture<'a, MapSummary> {
        let call = LibraryCall::SetMapTags(id.clone(), request.clone());
        self.answer(call, &self.set_map_tags)
    }

    fn list_trash(&self) -> LibraryFuture<'_, TrashListResponse> {
        self.answer(LibraryCall::ListTrash, &self.list_trash)
    }

    fn restore<'a>(&'a self, kind: TrashKind, id: &'a str) -> LibraryFuture<'a, RestoreResponse> {
        self.answer(LibraryCall::Restore(kind, id.to_owned()), &self.restore)
    }

    fn purge<'a>(&'a self, kind: TrashKind, id: &'a str) -> LibraryFuture<'a, ()> {
        self.answer(LibraryCall::Purge(kind, id.to_owned()), &self.purge)
    }

    fn empty_trash(&self) -> LibraryFuture<'_, ()> {
        self.answer(LibraryCall::EmptyTrash, &self.empty_trash)
    }
}

#[cfg(test)]
mod tests;
